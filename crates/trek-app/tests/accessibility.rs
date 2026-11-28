//! What a screen reader reads in Trek's window: the accessibility tree it builds once assistive
//! technology asks for one (`Window::activate_a11y` stands in for VoiceOver), read through
//! AccessKit's consumer, as the macOS, Windows and Linux adapters read it.
//!
//! The controls counted and the naming rule are the competitor benchmark's
//! (bench-report/scripts/axprobe.swift on branch bench/competitors-2026-11): a control has a name
//! when VoiceOver has a title, description, help or placeholder to say for it, or, for a text
//! field, its text.

mod common;

use accesskit_consumer::{Node, Tree, common_filter};
use common::{Trek, open, run};
use gpui_kit::TestAppContext;
use gpui_kit::accesskit::{Live, Role};
use trek_core::RunState;

/// The roles the benchmark counts as controls, as AccessKit's macOS adapter maps them (a tab is
/// a radio button there, a switch a checkbox).
fn is_control(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::DefaultButton
            | Role::CheckBox
            | Role::Switch
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::Link
            | Role::RadioButton
            | Role::Tab
            | Role::Slider
            | Role::ComboBox
            | Role::EditableComboBox
            | Role::DisclosureTriangle
            | Role::SpinButton
            | Role::Row
            | Role::Cell
    )
}

/// What VoiceOver says a control is called, by the benchmark's rule.
fn name(node: &Node) -> Option<String> {
    let said = node
        .label()
        .or_else(|| node.description())
        .or_else(|| node.placeholder().map(str::to_owned))
        .filter(|n| !n.trim().is_empty());
    if said.is_some() {
        return said;
    }
    let field = matches!(
        node.role(),
        Role::TextInput | Role::MultilineTextInput | Role::SearchInput | Role::Row | Role::Cell
    );
    field
        .then(|| node.value())
        .flatten()
        .filter(|v| !v.is_empty())
}

/// Every node VoiceOver is shown, in reading order.
fn shown<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    for child in node.filtered_children(common_filter) {
        out.push(child);
        shown(child, out);
    }
}

/// The window's tree on the next frame, assistive technology attached.
fn tree(trek: &Trek, cx: &mut TestAppContext) -> Tree {
    trek.window(cx, |window, _| window.activate_a11y());
    trek.render(cx);
    // Twice: the first frame after activation can't be told apart from a frame with nothing new.
    trek.render(cx);
    let update = trek
        .window(cx, |window, _| window.last_a11y_tree())
        .expect("a tree once assistive technology asks for one");
    Tree::new(update, true)
}

struct Reading {
    controls: usize,
    named: usize,
    unnamed: Vec<String>,
    /// Enabled controls the keyboard can't give focus to.
    unreachable: Vec<String>,
    texts: Vec<String>,
}

fn read(tree: &Tree) -> Reading {
    let mut nodes = vec![];
    shown(tree.state().root(), &mut nodes);
    let mut reading = Reading {
        controls: 0,
        named: 0,
        unnamed: vec![],
        unreachable: vec![],
        texts: vec![],
    };
    for node in &nodes {
        if node.role() == Role::Label {
            reading.texts.extend(node.value());
        }
        if is_control(node.role()) {
            reading.controls += 1;
            if !node.is_disabled() && !node.is_focusable(&common_filter) {
                reading
                    .unreachable
                    .push(format!("{:?} {:?}", node.role(), name(node)));
            }
            match name(node) {
                Some(_) => reading.named += 1,
                None => reading.unnamed.push(format!(
                    "{:?} {:?} (author id {:?})",
                    node.role(),
                    node.bounding_box(),
                    node.author_id()
                )),
            }
        }
    }
    reading
}

fn find<'a>(tree: &'a Tree, f: impl Fn(&Node) -> bool) -> Option<Node<'a>> {
    let mut nodes = vec![];
    shown(tree.state().root(), &mut nodes);
    nodes.into_iter().find(|n| f(n))
}

/// Nothing is built until assistive technology asks: the tree costs nothing without it.
#[test]
fn no_tree_is_built_until_assistive_technology_asks() {
    run(async |cx| {
        let trek = open(cx);
        trek.render(cx);
        assert!(
            trek.window(cx, |window, _| !window.is_a11y_active()
                && window.last_a11y_tree().is_none()),
            "no tree without assistive technology"
        );
    });
}

/// The window after a finished turn: nearly every control has a name, the sidebar's row says the
/// thread's title, the transcript's messages are groups of their text, and the composer is a
/// text field named for what it's for.
#[test]
fn a_screen_reader_can_name_the_controls_and_read_the_text() {
    run(async |cx| {
        let trek = open(cx);
        let id = trek.send(cx, "Describe the trailhead signs");
        trek.wait_done(cx, &id, RunState::Idle).await;
        let tree = tree(&trek, cx);
        let reading = read(&tree);

        assert!(
            reading.controls >= 15,
            "a working window's controls: {}",
            reading.controls
        );
        let share = reading.named as f64 / reading.controls as f64;
        assert!(
            share >= 0.95,
            "{} of {} controls named; unnamed: {:#?}",
            reading.named,
            reading.controls,
            reading.unnamed
        );

        assert!(
            reading.unreachable.is_empty(),
            "the keyboard reaches every control: {:#?}",
            reading.unreachable
        );

        let title = trek.read(cx, |ws, _| ws.thread(&id).unwrap().title.clone());
        let row = find(&tree, |n| {
            n.role() == Role::Button && n.label().is_some_and(|l| l.contains(&title))
        });
        assert!(row.is_some(), "the sidebar row reads the title {title:?}");

        let you = find(&tree, |n| {
            n.role() == Role::Group && n.label().as_deref() == Some("You")
        })
        .expect("the user's message is a group named for who sent it");
        let mut inside = vec![];
        shown(you, &mut inside);
        assert!(
            inside.iter().any(|n| n
                .value()
                .is_some_and(|v| v.contains("Describe the trailhead signs"))),
            "the message's text is read inside it"
        );

        assert!(
            find(&tree, |n| n.role() == Role::MultilineTextInput
                && n.label().as_deref() == Some("Message"))
            .is_some(),
            "the composer is a text field named Message"
        );
        assert!(
            reading.texts.len() >= 10,
            "visible text is readable: {:?}",
            reading.texts
        );
    });
}

/// An icon-only button is named by its tooltip, without the shortcut in it.
#[test]
fn icon_buttons_are_named_by_their_tooltips() {
    assert_eq!(trek_app::ui::spoken("Settings (⌘,)"), "Settings");
    assert_eq!(trek_app::ui::spoken("New thread (Ctrl+N)"), "New thread");
    assert_eq!(trek_app::ui::spoken("Open (2 files)"), "Open (2 files)");
    assert_eq!(trek_app::ui::spoken("Copy"), "Copy");
}

/// A turn is announced as it starts and as it ends, through a live region: not on a thread only
/// opened.
#[test]
fn a_finished_turn_is_announced() {
    run(async |cx| {
        let trek = open(cx);
        let announcer = |tree: &Tree| {
            find(tree, |n| {
                n.role() == Role::Status && n.live() == Live::Polite
            })
            .and_then(|n| n.value())
        };
        let id = trek.send(cx, "mock:long 2s");
        let working = tree(&trek, cx);
        assert!(
            trek.read(cx, |ws, _| ws.turn_running(&id)),
            "the turn is still under way"
        );
        assert!(
            announcer(&working).is_some_and(|v| v.ends_with("is working")),
            "working: {:?}",
            announcer(&working)
        );
        trek.wait_done(cx, &id, RunState::Idle).await;
        let done = tree(&trek, cx);
        assert!(
            announcer(&done).is_some_and(|v| v.ends_with("finished")),
            "finished: {:?}",
            announcer(&done)
        );
    });
}

/// What a click does, a screen reader's press does: a sidebar row opens its thread.
#[test]
fn pressing_a_row_through_assistive_technology_opens_it() {
    run(async |cx| {
        let trek = open(cx);
        let first = trek.send(cx, "First trail");
        trek.wait_done(cx, &first, RunState::Idle).await;
        let project = trek.project.clone();
        trek.update(cx, |ws, cx| {
            ws.navigate(
                trek_app::workspace::Route::Draft {
                    project: Some(project),
                },
                cx,
            )
        });
        let tree = tree(&trek, cx);
        let title = trek.read(cx, |ws, _| ws.thread(&first).unwrap().title.clone());
        let row = find(&tree, |n| {
            n.role() == Role::Button && n.label().is_some_and(|l| l.contains(&title))
        })
        .expect("the row");
        assert!(row.is_clickable(&common_filter), "a row can be pressed");
        // The consumer's id holds the node's own id in its upper half.
        let target = gpui_kit::accesskit::NodeId((u128::from(row.id()) >> 64) as u64);
        trek.window(cx, |window, cx| {
            window.dispatch_a11y_action(
                gpui_kit::accesskit::ActionRequest {
                    action: gpui_kit::accesskit::Action::Click,
                    target_tree: gpui_kit::accesskit::TreeId::ROOT,
                    target_node: target,
                    data: None,
                },
                cx,
            )
        });
        cx.run_until_parked();
        assert_eq!(
            trek.read(cx, |ws, _| ws.route.clone()),
            trek_app::workspace::Route::Thread(first),
            "the row opened its thread"
        );
    });
}
