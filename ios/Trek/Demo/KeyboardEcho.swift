import UIKit

/// `-TrekDemoKeyboardEcho n` (debug builds): `n` seconds after a message goes, the field being
/// typed in is handed the message again through UIKit's text input, as the system keyboard does
/// when a dictation's final result lands after the field was cleared (2026-11-29: a dictated steer
/// stayed in the composer after it went). `-TrekDemoKeyboardEchoRevised YES`: the words come back
/// as dictation's last pass leaves them, capitalised and with a full stop.
enum KeyboardEcho {
    static var delay: Double {
        #if DEBUG
        UserDefaults.standard.double(forKey: "TrekDemoKeyboardEcho")
        #else
        0
        #endif
    }

    static func after(sending text: String) {
        guard delay > 0, !text.isEmpty else { return }
        let revised = UserDefaults.standard.bool(forKey: "TrekDemoKeyboardEchoRevised")
        let back = revised ? (text.prefix(1).uppercased() + text.dropFirst() + ".") : text
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
            guard let field = FirstResponder.find() as? (UIView & UITextInput) else { return }
            field.insertText(back)
        }
    }
}
