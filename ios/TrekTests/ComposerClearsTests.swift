import Foundation
import SwiftUI
import Testing
import UIKit
@testable import Trek

/// The composer empties as soon as a message is taken, every way one goes, and stays empty when
/// the keyboard writes the message back (2026-11-29: the owner's dictated steer went, showed in
/// the thread, and stayed in the composer). A message that truly didn't go comes back, with an
/// error that says so.
@MainActor
struct ComposerClearsTests {
    /// The owner's message, as sent from the composer.
    static let said = "Two issues I noticed on the iPhone. First is no wrapping or warping of text so just see … second is when I click on the banner notification and it brings me to the trek app. I get that annoying not connected to that machine thingy which is annoying because it’s not true and I just have to ignore it, but I don’t want that to keep happening. Fix these things, wait for the other trek related threads to be done and prs all pass and all are merged, then go ahead and do that big new release"

    private final class Clock {
        var t = Date()
    }

    private func setUp(_ backend: Backend = RecordingBackend(), state: ConnectionState = .connected)
        -> (AppModel, HostLink, String, Clock) {
        let link = HostLink(paired: .demo, backend: backend)
        link.connection = state
        let model = AppModel(drafts: DraftStore(url: nil))
        model.allowSharing()   // asked and allowed earlier (SharingTests)
        model.links = [link]
        let tid = link.qualified("t1")
        let clock = Clock()
        model.composer(tid).now = { clock.t }
        model.composer(tid).later = { $0() }
        return (model, link, tid, clock)
    }

    /// As the thread's screen sends (`ThreadScreen.send`, no files): taken out of the composer,
    /// then sent with what was taken held for a refusal.
    private func send(_ model: AppModel, _ tid: String, mode: SendMode?) {
        let held = model.takeComposed(tid)
        model.send(held.text, to: tid, mode: mode, held: held)
    }

    private func ack(_ model: AppModel, _ link: HostLink, _ backend: RecordingBackend) throws {
        model.handle(.ack(re: try #require(backend.sent.last?.id), threadId: nil), from: link)
    }

    // MARK: Each way a message goes

    @Test(arguments: [nil, SendMode.steer, SendMode.queue] as [SendMode?])
    func theComposerEmptiesAsTheMessageGoesAndStaysEmpty(mode: SendMode?) throws {
        let backend = RecordingBackend()
        let (model, link, tid, _) = setUp(backend)
        let c = model.composer(tid)
        c.draft = Self.said
        send(model, tid, mode: mode)
        #expect(c.draft.isEmpty, "empty as it goes")
        try ack(model, link, backend)
        #expect(c.draft.isEmpty, "and once the Mac has it")
        #expect(model.drafts.text(tid) ?? "" == "", "the kept draft is empty too")
    }

    @Test func aDictatedSteerWrittenBackSecondsLaterStaysGone() throws {
        // The owner's case: a turn running, the message steered in, and dictation's last pass
        // handing the words back to the field a moment after it was cleared.
        let backend = RecordingBackend()
        let (model, link, tid, clock) = setUp(backend)
        let c = model.composer(tid)
        c.draft = Self.said
        send(model, tid, mode: .steer)
        try ack(model, link, backend)
        clock.t += 2.5
        c.draft = Self.said
        #expect(c.draft.isEmpty)
        #expect(c.echoDropped.count == 1 && c.echoDropped.text == Self.said, "the field is told to let go of them too")
        #expect(model.drafts.text(tid) ?? "" == "", "nor is it kept as the thread's draft")
    }

    @Test func aWriteBackInTheSameUpdateAsTheClearingStaysGone() {
        // The field hands its text back while the send is still clearing it: a view comparing
        // before and after sees no change at all, so the composer must catch it itself.
        let (model, _, tid, _) = setUp()
        let c = model.composer(tid)
        c.draft = "Ship the release once CI is green"
        send(model, tid, mode: .steer)
        c.draft = "Ship the release once CI is green"
        #expect(c.draft.isEmpty)
    }

    @Test func withFilesItEmptiesOnceTheMacHasItThenStaysEmpty() throws {
        // Videos and files go up first; the composer keeps the message until the Mac takes it.
        let backend = RecordingBackend()
        let (model, link, tid, clock) = setUp(backend)
        let c = model.composer(tid)
        c.draft = "Here's the recording"
        model.send(c.draft, to: tid, mode: .queue, files: ["up-1"], sent: { c.cleared(after: c.draft) })
        #expect(c.draft == "Here's the recording", "waits as it is until the Mac has it")
        try ack(model, link, backend)
        #expect(c.draft.isEmpty)
        clock.t += 1
        c.draft = "Here's the recording"
        #expect(c.draft.isEmpty)
    }

    // MARK: A message that didn't go

    @Test func aRefusedMessageComesBackWithItsReason() throws {
        let backend = RecordingBackend()
        let (model, link, tid, _) = setUp(backend)
        let c = model.composer(tid)
        c.draft = "Run it again"
        send(model, tid, mode: .steer)
        model.handle(.error(re: try #require(backend.sent.last?.id), code: .hostError, message: "That thread is busy"), from: link)
        #expect(c.draft == "Run it again")
        #expect(model.toast?.isError == true)
    }

    @Test func aMessageSentWhileReconnectingComesBackAtOnceSaying() {
        // Not connected yet: nothing went, so it's back in the composer, with why.
        final class Unready: Backend {
            var onMessage: ((ServerMessage) -> Void)?
            var onState: ((ConnectionState) -> Void)?
            func start() {}
            func wake() {}
            func stop() {}
            func send(_ message: ClientMessage, id: String?) -> Bool { false }
        }
        let (model, link, tid, _) = setUp(Unready(), state: .connecting)
        let c = model.composer(tid)
        c.draft = "Merge it"
        send(model, tid, mode: nil)
        #expect(c.draft == "Merge it")
        #expect(model.toast?.text.contains(link.name) == true)
    }

    // MARK: What the keyboard writes back

    @Test func whatDictationHandsBack() {
        // As its last pass leaves it: capitals and punctuation changed, a word heard again.
        #expect(ComposerState.isEcho("two issues i noticed on the iphone first is no wrapping or warping of text", of:
                                     "Two issues I noticed on the iPhone. First is no wrapping or warping of text"))
        #expect(ComposerState.isEcho("Two issues I noticed on the iPhone. First is no wrapping or working of text.", of:
                                     "Two issues I noticed on the iPhone. First is no wrapping or warping of text"))
        // The phrase it was still finishing.
        #expect(ComposerState.isEcho("then go ahead and do that big new release", of: Self.said))
        // Not a single word: a suggestion tapped to start the next message.
        #expect(!ComposerState.isEcho("then", of: Self.said))
        // Not something else.
        #expect(!ComposerState.isEcho("Also look at the Windows build", of: Self.said))
    }

    @Test func aMessagePutBackOnPurposeStays() {
        let c = ComposerState()
        c.later = { $0() }
        c.draft = "Rename the helper"
        c.cleared(after: c.draft)
        // Edit or rewind puts it back: the user's, however soon.
        c.put("Rename the helper")
        #expect(c.draft == "Rename the helper")
    }

    @Test func aSuggestionTappedAfterSendingStays() {
        let c = ComposerState()
        c.later = { $0() }
        c.draft = Self.said
        c.cleared(after: c.draft)
        c.draft = "Fix "
        #expect(c.draft == "Fix ")
    }

    // MARK: The field on screen, not only the draft

    private struct Harness: View {
        @Bindable var c: ComposerState
        var body: some View {
            Composer(text: $c.draft, mode: $c.mode, photos: $c.photos, files: $c.files, placeholder: "Message",
                     working: true, echoDropped: c.echoDropped, send: {}, stop: {})
        }
    }

    private func textView(in view: UIView) -> UITextView? {
        if let tv = view as? UITextView { return tv }
        for v in view.subviews { if let tv = textView(in: v) { return tv } }
        return nil
    }

    private func settle(_ hc: UIViewController) async {
        for _ in 0..<6 {
            try? await Task.sleep(for: .milliseconds(30))
            hc.view.layoutIfNeeded()
        }
    }

    private func hosted(_ c: ComposerState) async throws -> (UIWindow, UIViewController, UITextView) {
        let hc = UIHostingController(rootView: Harness(c: c).environment(AppModel()))
        // In the app's scene, where the composer looks for the field being typed in.
        let scene = try #require(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let window = UIWindow(windowScene: scene)
        window.frame = CGRect(x: 0, y: 0, width: 393, height: 200)
        window.rootViewController = hc
        window.makeKeyAndVisible()
        await settle(hc)
        let tv = try #require(textView(in: hc.view))
        #expect(tv.becomeFirstResponder())
        return (window, hc, tv)
    }

    @Test func theFieldItselfEmptiesWhenTheKeyboardsWordsAreDropped() async throws {
        // Seen in the Simulator: the write-back dropped, the draft empty, and the field still
        // showing every word (SwiftUI didn't hand it the empty draft), so the next keystroke
        // brought them all back. The composer empties the field itself.
        let c = ComposerState()
        let (window, hc, tv) = try await hosted(c)
        defer { window.isHidden = true }
        let said = "Steer it towards the release"
        tv.insertText(said)
        await settle(hc)
        c.cleared(after: c.draft)
        await settle(hc)
        #expect(tv.text.isEmpty, "the send emptied the field")

        // The keyboard's write-back, dropped from the draft (`echoDropped`), and the field left
        // as it was: showing the words, behind SwiftUI's back.
        tv.text = said
        c.echoDropped = (1, said)
        await settle(hc)
        #expect(c.draft.isEmpty)
        #expect(tv.text.isEmpty, "the field shows nothing either")

        tv.insertText("ok")
        await settle(hc)
        #expect(c.draft == "ok" && tv.text == "ok", "what's typed next is only that")
    }

    @Test func aFieldShowingSomethingElseIsLeftAlone() async throws {
        let c = ComposerState()
        let (window, hc, tv) = try await hosted(c)
        defer { window.isHidden = true }
        tv.insertText("A new thought")
        await settle(hc)
        FieldEcho.clear("Steer it towards the release")
        await settle(hc)
        #expect(tv.text == "A new thought" && c.draft == "A new thought")
    }
}
