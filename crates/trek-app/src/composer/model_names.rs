//! How the model menu fits a model's name into its row: the provider an agent puts in front of
//! it ("Google/Gemini 3.1 Pro Preview", OpenRouter's "Google: Gemini 3.1 Pro Preview") becomes the
//! label of a group of rows, and a name still too long for its row loses its middle, not its end,
//! so what tells it from its neighbours ("Custom Tools", "(batch)", a date) stays.

/// The provider a model's name starts with, and the rest: `("Google", "Gemini 3.1 Pro")` for
/// OpenCode's "Google/Gemini 3.1 Pro" and OpenRouter's "Google: Gemini 3.1 Pro". `None` for a
/// name that names no provider ("Opus 4.8", "gpt-5.5", Ollama's "qwen3:8b" and
/// "huihui_ai/qwen3:8b", which are ids, not names).
pub fn split_provider(name: &str) -> Option<(&str, &str)> {
    let name = name.trim();
    // OpenRouter: "Provider: Name".
    if let Some((provider, rest)) = name.split_once(": ") {
        let (provider, rest) = (provider.trim(), rest.trim());
        if !provider.is_empty()
            && provider.chars().count() <= 32
            && !provider.contains('/')
            && !rest.is_empty()
        {
            return Some((provider, rest));
        }
    }
    // OpenCode and the agents built on it: "Provider/Name". Only a name after the slash, with a
    // space or a capital in it: "hf.co/unsloth/Qwen3-GGUF:Q4" and "huihui_ai/qwen3:8b" are paths.
    let (provider, rest) = name.split_once('/')?;
    let (provider, rest) = (provider.trim(), rest.trim());
    let named = rest.contains(' ') || rest.chars().any(|c| c.is_uppercase());
    (!provider.is_empty()
        && provider.chars().count() <= 32
        && !provider.contains(':')
        && !rest.is_empty()
        && !rest.contains('/')
        && named)
        .then_some((provider, rest))
}

/// What a row shows of `name`: the name without the provider its group is labelled with.
pub fn row_name(name: &str) -> &str {
    split_provider(name).map_or(name.trim(), |(_, rest)| rest)
}

/// What a screen reader says for a row: the whole name, provider and all ("Google Gemini 3.1 Pro").
pub fn spoken_name(name: &str) -> String {
    match split_provider(name) {
        Some((provider, rest)) => format!("{provider} {rest}"),
        None => name.trim().to_string(),
    }
}

/// `items` with the ones of each provider together, in the order each provider first comes,
/// after those that name none (an agent's own "Auto" stays first). Within a group, the agent's
/// order.
pub fn group_by_provider<T>(items: Vec<T>, name: impl Fn(&T) -> &str) -> Vec<T> {
    let mut order: Vec<Option<String>> = vec![None];
    let mut keyed: Vec<(usize, T)> = Vec::with_capacity(items.len());
    for item in items {
        let provider = split_provider(name(&item)).map(|(p, _)| p.to_lowercase());
        let at = match order.iter().position(|p| *p == provider) {
            Some(at) => at,
            None => {
                order.push(provider);
                order.len() - 1
            }
        };
        keyed.push((at, item));
    }
    // Stable: the agent's order within each group.
    keyed.sort_by_key(|(at, _)| *at);
    keyed.into_iter().map(|(_, item)| item).collect()
}

/// The group label shown before the row at `i` in a grouped list (`names`, the rows' names):
/// its provider, where it differs from the row before's. Rows naming no provider have none.
pub fn group_label_before<'a>(names: &[&'a str], i: usize) -> Option<&'a str> {
    let provider = split_provider(names.get(i)?).map(|(p, _)| p)?;
    let before = i
        .checked_sub(1)
        .and_then(|j| split_provider(names[j]))
        .map(|(p, _)| p);
    (!before.is_some_and(|b| b.eq_ignore_ascii_case(provider))).then_some(provider)
}

/// Whether a model named `name` with id `id` is what `query` asks for: every word of it in the
/// name or the id, ignoring case, so "google gemini" finds "Google/Gemini 3.1 Pro" and "gemini
/// pro" finds it too.
pub fn search_matches(query: &str, name: &str, id: &str) -> bool {
    let hay = format!("{} {}", name.to_lowercase(), id.to_lowercase());
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| hay.contains(word))
}

const ELLIPSIS: &str = "…";

/// `text` cut in its middle to fit `budget` wide, as `width` measures text in the row's font, or
/// `None` when it fits whole. Whole words from the start and from the end, the pair that keeps
/// the most ("Gemini 3.1 Pro… Custom Tools"), always with the last word, which most often tells a
/// model from its neighbours (a date, "(batch)", "Lite"). A name whose words leave too much room
/// unused (one long id) is cut by character instead, two thirds before the "…".
#[cfg(test)]
pub fn middle_cut(text: &str, budget: f32, width: impl Fn(&str) -> f32) -> Option<String> {
    middle_cut_avoiding(text, budget, &width, &|_| false, false)
}

/// [`middle_cut`], passing over a cut that `taken` says would read as another row's name.
fn middle_cut_avoiding(
    text: &str,
    budget: f32,
    width: &impl Fn(&str) -> f32,
    taken: &dyn Fn(&str) -> bool,
    tail_optional: bool,
) -> Option<String> {
    let text = text.trim();
    if width(text) <= budget {
        return None;
    }
    let room = budget - width(ELLIPSIS);
    if room <= 0. {
        return Some(ELLIPSIS.to_string());
    }
    // Words, and how a cut joins them: a name breaks at its spaces ("Gemini 3.1 Pro… Custom
    // Tools"); an id with none at its separators, never inside a token
    // ("hf.co/unsloth/Qwen3-Coder-30B…GGUF:Q4_K_M").
    let spaced = text.contains(' ');
    let breaks = |c: char| {
        if spaced {
            c == ' '
        } else {
            matches!(c, '/' | '-' | ':')
        }
    };
    // Each word's start and end, its separator left out.
    let mut words: Vec<(usize, usize)> = vec![];
    let mut at = None;
    for (i, c) in text.char_indices() {
        match (breaks(c), at) {
            (false, None) => at = Some(i),
            (true, Some(s)) => {
                words.push((s, i));
                at = None;
            }
            _ => {}
        }
    }
    if let Some(s) = at {
        words.push((s, text.len()));
    }
    let join = if spaced { " " } else { "" };
    let n = words.len();
    let mut best: Option<(f32, f32, String)> = None;
    for k in 1..n {
        let front = text[..words[k - 1].1].trim_end_matches(['-', '(', ',', ':', '/', '_']);
        if front.is_empty() {
            continue;
        }
        let front_w = width(front);
        if front_w > room {
            break;
        }
        // The most words from the end that fit beside these, and never the whole name; none
        // at all only where the end may go (a short slot: "Deep Research Max…").
        let least = usize::from(!tail_optional);
        for m in (least..n - k).rev() {
            let tail = match m {
                0 => "",
                // A tag keeps its colon: "…:Q4_K_M".
                _ if !spaced && text[..words[n - m].0].ends_with(':') => {
                    &text[words[n - m].0 - 1..]
                }
                _ => &text[words[n - m].0..],
            };
            let gap = if m == 0 { "" } else { join };
            let kept = front_w + width(gap) + width(tail);
            if kept <= room {
                let cut = format!("{front}{ELLIPSIS}{gap}{tail}");
                if taken(&cut) {
                    continue; // Fewer words from the end, then.
                }
                // The start a little ahead: it has the family and version ("Gemini 3.1 Pro"); an
                // id's more so, its middle being a model's size and its end a file's format.
                let score = kept + front_w * if spaced { 0.15 } else { 0.5 };
                if best.as_ref().is_none_or(|(s, ..)| score > *s) {
                    best = Some((score, kept, cut));
                }
                break; // Fewer words from the end keep less.
            }
        }
    }
    match best {
        Some((_, kept, cut)) if kept >= room * 0.6 => Some(cut),
        _ => Some(cut_by_chars(text, room, &width)),
    }
}

/// `text` fit to a short slot (`budget` wide), or `None` when it fits whole: as [`middle_cut`],
/// but it may also end at a word ("Deep Research Max…"), where that keeps the most.
pub fn short_cut(text: &str, budget: f32, width: impl Fn(&str) -> f32) -> Option<String> {
    middle_cut_avoiding(text, budget, &width, &|_| false, true)
}

/// [`middle_cut`] for a list of rows, each name with its own room, where no row's cut may read
/// as another row's name: "Deep Research… Preview (Apr-21-2026)" for "Deep Research Max Preview
/// (Apr-21-2026)" beside "Deep Research Preview (Apr-21-2026)" says the wrong one, so that row
/// keeps "Max" ("Deep Research Max… (Apr-21-2026)"), or is cut by character when no words can.
pub fn middle_cuts(rows: &[(&str, f32)], width: impl Fn(&str) -> f32) -> Vec<Option<String>> {
    let plain: Vec<String> = rows.iter().map(|(n, _)| words_of(n)).collect();
    let mut cuts: Vec<Option<String>> = vec![None; rows.len()];
    for (i, (name, budget)) in rows.iter().enumerate() {
        let taken = |cut: &str| {
            let cut = words_of(cut);
            plain
                .iter()
                .enumerate()
                .any(|(j, other)| j != i && *other == cut)
        };
        cuts[i] = middle_cut_avoiding(name, *budget, &width, &taken, false);
    }
    // Two rows cut the same way (both lost the words that told them apart).
    let shown: Vec<String> = cuts
        .iter()
        .zip(&plain)
        .map(|(c, p)| c.as_deref().map_or_else(|| p.clone(), words_of))
        .collect();
    for (i, (name, budget)) in rows.iter().enumerate() {
        let room = budget - width(ELLIPSIS);
        let clash = cuts[i].is_some()
            && shown
                .iter()
                .enumerate()
                .any(|(j, s)| j != i && *s == shown[i]);
        if clash && room > 0. {
            cuts[i] = Some(cut_by_chars(name.trim(), room, &width));
        }
    }
    cuts
}

/// `text`'s words alone, as a reader takes them in: no "…", one space between.
fn words_of(text: &str) -> String {
    text.replace(ELLIPSIS, " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where the row at `i` of a grouped list (`names`, the rows' names) is among the list's
/// children, its group labels counted in.
pub fn child_index(names: &[&str], i: usize) -> usize {
    let labels = (0..names.len().min(i + 1))
        .filter(|&j| group_label_before(names, j).is_some())
        .count();
    i + labels
}

/// `text` with two thirds of `room` from its start and a third from its end, by character.
fn cut_by_chars(text: &str, room: f32, width: &impl Fn(&str) -> f32) -> String {
    let front_room = room * (2. / 3.);
    let mut front = 0;
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        if width(&text[..end]) > front_room {
            break;
        }
        front = end;
    }
    let back_room = room - width(&text[..front]);
    let mut back = text.len();
    for (i, _) in text.char_indices().rev() {
        if i < front || width(&text[i..]) > back_room {
            break;
        }
        back = i;
    }
    format!(
        "{}{ELLIPSIS}{}",
        text[..front].trim_end(),
        text[back..].trim_start()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character 7 wide, the ellipsis 7: what fits is a count anyone can check.
    fn mono(s: &str) -> f32 {
        s.chars().count() as f32 * 7.
    }

    /// Narrow letters narrower, as a real font has them: the cut follows width, not a count.
    fn proportional(s: &str) -> f32 {
        s.chars()
            .map(|c| match c {
                'i' | 'l' | '.' | ' ' | '(' | ')' | '-' | 'I' | 't' | 'f' | 'r' => 3.,
                'M' | 'W' | 'm' | 'w' => 10.,
                c if c.is_uppercase() => 8.,
                _ => 6.,
            })
            .sum()
    }

    #[test]
    fn the_provider_comes_off_opencode_and_openrouter_names() {
        assert_eq!(
            split_provider("Google/Gemini 3.1 Pro Preview"),
            Some(("Google", "Gemini 3.1 Pro Preview"))
        );
        assert_eq!(
            split_provider("abliteration.ai/Abliterated Model Large"),
            Some(("abliteration.ai", "Abliterated Model Large"))
        );
        assert_eq!(
            split_provider("OpenCode Go/GLM-5.3"),
            Some(("OpenCode Go", "GLM-5.3"))
        );
        assert_eq!(split_provider("Groq/Whisper"), Some(("Groq", "Whisper")));
        assert_eq!(
            split_provider("Google: Gemini 3.1 Pro Preview (batch)"),
            Some(("Google", "Gemini 3.1 Pro Preview (batch)"))
        );
        assert_eq!(
            split_provider("Thinking Machines: Inkling Small"),
            Some(("Thinking Machines", "Inkling Small"))
        );
    }

    #[test]
    fn ids_and_plain_names_keep_their_whole_name() {
        for name in [
            "Opus 4.8 (1M context)",
            "gpt-5.5",
            "Auto",
            "qwen3-coder:30b",
            "llama3.2",
            "huihui_ai/qwen3-abliterated:8b",
            "hf.co/unsloth/Qwen3-Coder-30B-A3B-Instruct-GGUF:Q4_K_M",
            "google/gemini-3.1-pro-preview",
            "/leading slash",
        ] {
            assert_eq!(split_provider(name), None, "{name}");
            assert_eq!(row_name(name), name);
        }
    }

    #[test]
    fn rows_group_by_provider_in_the_agents_order() {
        let names = vec![
            "Auto",
            "Google/Gemini 3 Flash",
            "abliteration.ai/Abliterated Model",
            "Google/Gemini 3.1 Pro",
            "Groq/Whisper",
            "abliteration.ai/Abliterated Model Large",
            "Plain",
        ];
        let grouped = group_by_provider(names, |n| n);
        assert_eq!(
            grouped,
            vec![
                "Auto",
                "Plain",
                "Google/Gemini 3 Flash",
                "Google/Gemini 3.1 Pro",
                "abliteration.ai/Abliterated Model",
                "abliteration.ai/Abliterated Model Large",
                "Groq/Whisper",
            ]
        );
        let labels: Vec<Option<&str>> = (0..grouped.len())
            .map(|i| group_label_before(&grouped, i))
            .collect();
        assert_eq!(
            labels,
            vec![
                None,
                None,
                Some("Google"),
                None,
                Some("abliteration.ai"),
                None,
                Some("Groq"),
            ]
        );
    }

    #[test]
    fn the_same_provider_spelled_two_ways_is_one_group() {
        let grouped = group_by_provider(
            vec!["Google: Gemini 3", "OpenAI: GPT-5", "google: Gemma 4"],
            |n| n,
        );
        assert_eq!(
            grouped,
            vec!["Google: Gemini 3", "google: Gemma 4", "OpenAI: GPT-5"]
        );
        assert_eq!(group_label_before(&grouped, 1), None);
    }

    #[test]
    fn rows_say_the_provider_to_a_screen_reader() {
        assert_eq!(
            spoken_name("Google/Gemini 3.1 Pro Preview"),
            "Google Gemini 3.1 Pro Preview"
        );
        assert_eq!(spoken_name("Google: Gemini 3"), "Google Gemini 3");
        assert_eq!(spoken_name("Opus 4.8"), "Opus 4.8");
    }

    #[test]
    fn search_finds_every_word_in_name_or_id() {
        let (name, id) = (
            "Google/Gemini 3.1 Pro Preview",
            "google/gemini-3.1-pro-preview",
        );
        assert!(search_matches("google gemini", name, id));
        assert!(search_matches("Gemini  PRO", name, id));
        assert!(search_matches("gemini-3.1", name, id));
        assert!(search_matches("", name, id));
        assert!(!search_matches("google flash", name, id));
        assert!(search_matches(
            "openrouter gemini",
            "Google: Gemini 3",
            "openrouter/google/gemini-3"
        ));
    }

    #[test]
    fn a_name_that_fits_is_not_cut() {
        assert_eq!(middle_cut("Gemini 3.1 Pro", 200., mono), None);
        assert_eq!(middle_cut("Gemini 3.1 Pro", 14. * 7., mono), None);
    }

    #[test]
    fn a_long_name_keeps_its_distinguishing_end() {
        let cut = middle_cut("Gemini 3.1 Pro Preview Custom Tools", 200., mono).unwrap();
        assert_eq!(cut, "Gemini 3.1 Pro… Custom Tools");
        assert!(mono(&cut) <= 200., "{cut} is {}", mono(&cut));

        let cut = middle_cut("Deep Research Max Preview (Apr-21-2026)", 200., mono).unwrap();
        assert_eq!(cut, "Deep Research… (Apr-21-2026)");

        let cut = middle_cut("Gemini 3.1 Flash Live Preview", 175., mono).unwrap();
        assert_eq!(cut, "Gemini 3.1 Flash… Preview");
    }

    #[test]
    fn neighbours_that_differ_at_the_end_still_differ_once_cut() {
        let names = [
            "DeepSeek V4.1 Flash 1017 (batch)",
            "DeepSeek V4.1 Flash 1017 (flex)",
            "Gemini 3.1 Pro Preview Custom Tools",
            "Gemini 3.1 Pro Preview (batch)",
        ];
        let cuts: Vec<String> = names
            .iter()
            .map(|n| middle_cut(n, 150., proportional).unwrap_or_else(|| n.to_string()))
            .collect();
        for (n, c) in names.iter().zip(&cuts) {
            assert!(proportional(c) <= 150., "{c}");
            let last = n.rsplit(' ').next().unwrap();
            assert!(c.ends_with(last), "{n} → {c}");
        }
        let unique: std::collections::HashSet<_> = cuts.iter().collect();
        assert_eq!(unique.len(), cuts.len(), "{cuts:?}");
    }

    #[test]
    fn names_that_would_be_cut_the_same_are_cut_apart() {
        let names = [
            "Deep Research Max Preview (Apr-21-2026)",
            "Deep Research Preview (Apr-21-2026)",
            "Gemini 3.1 Pro",
        ];
        let rows: Vec<(&str, f32)> = names.iter().map(|n| (*n, 200.)).collect();
        let cuts = middle_cuts(&rows, mono);
        let a = cuts[0].clone().unwrap();
        let b = cuts[1].clone().unwrap();
        assert_ne!(a, b);
        assert!(a.starts_with("Deep Research Max"), "{a}");
        assert!(mono(&a) <= 200. && mono(&b) <= 200.);
        assert_eq!(cuts[2], None);
    }

    #[test]
    fn a_cut_never_reads_as_the_row_beside_it() {
        // The chosen row (less room, for its tick) beside one that fits whole: dropping "Max"
        // would leave "Deep Research… Preview (Apr-21-2026)", its neighbour's name.
        let rows = [
            ("Deep Research Max Preview (Apr-21-2026)", 36. * 7.),
            ("Deep Research Preview (Apr-21-2026)", 40. * 7.),
        ];
        let cuts = middle_cuts(&rows, mono);
        assert_eq!(cuts[1], None);
        let a = cuts[0].clone().unwrap();
        assert!(a.contains("Max"), "{a}");
        assert!(a.ends_with("(Apr-21-2026)"), "{a}");
        assert!(mono(&a) <= 36. * 7., "{a}");
    }

    #[test]
    fn the_keyboards_row_is_found_among_the_labels() {
        let names = [
            "Auto",
            "Google/Gemini 3",
            "Google/Gemini 3.1",
            "Groq/Whisper",
        ];
        // Auto, [Google], Gemini 3, Gemini 3.1, [Groq], Whisper, then the "Use …" row.
        assert_eq!(child_index(&names, 0), 0);
        assert_eq!(child_index(&names, 1), 2);
        assert_eq!(child_index(&names, 2), 3);
        assert_eq!(child_index(&names, 3), 5);
        assert_eq!(child_index(&names, 4), 6);
    }

    #[test]
    fn the_cut_follows_measured_width_not_a_count() {
        // As many characters, but wide ones: the wide name is cut where the narrow one isn't.
        assert_eq!(middle_cut("illil tiltil fill", 70., proportional), None);
        assert!(middle_cut("MWMWM WMWMW MWMWM", 70., proportional).is_some());
        let cut = middle_cut("Wide Mammoth Mountain Wombat Name", 120., proportional).unwrap();
        assert!(proportional(&cut) <= 120., "{cut}");
    }

    #[test]
    fn one_long_word_is_cut_by_width_from_both_ends() {
        let cut = middle_cut("deepseek-v4.1-flash-1017-batch-experimental", 140., mono).unwrap();
        assert!(mono(&cut) <= 140., "{cut}");
        assert!(cut.starts_with("deepseek"), "{cut}");
        assert!(cut.ends_with("mental"), "{cut}");
    }

    #[test]
    fn an_id_is_cut_at_its_separators_not_inside_a_token() {
        let id = "hf.co/unsloth/Qwen3-Coder-30B-A3B-Instruct-GGUF:Q4_K_M";
        let cut = middle_cut(id, 40. * 7., mono).unwrap();
        assert!(mono(&cut) <= 40. * 7., "{cut}");
        assert!(
            cut.ends_with("GGUF:Q4_K_M") || cut.ends_with(":Q4_K_M"),
            "{cut}"
        );
        assert!(cut.contains("Qwen3-Coder-30B"), "{cut}");
        // No token is broken: what's either side of the "…" is whole.
        let (front, back) = cut.split_once('…').unwrap();
        assert!(
            id.contains(&format!("{front}-")) || id.contains(&format!("{front}/")),
            "{cut}"
        );
        assert!(id.ends_with(back), "{cut}");
        let tokens: Vec<&str> = id.split(['/', '-', ':']).collect();
        let first_back = back
            .trim_start_matches(':')
            .split(['/', '-', ':'])
            .next()
            .unwrap();
        assert!(tokens.contains(&first_back), "{cut}");
    }

    #[test]
    fn a_short_slot_may_end_at_a_word() {
        let cut = short_cut("Deep Research Max Preview (Apr-21-2026)", 20. * 7., mono).unwrap();
        assert_eq!(cut, "Deep Research Max…");
        assert_eq!(short_cut("Gemini 3.1 Pro", 20. * 7., mono), None);
    }

    #[test]
    fn no_room_is_an_ellipsis() {
        assert_eq!(middle_cut("Gemini", 3., mono).as_deref(), Some("…"));
    }
}
