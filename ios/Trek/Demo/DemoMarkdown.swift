import Foundation

/// A demo thread whose answer is written as agents write on the Mac (`t-markdown`): the recap under
/// its rule, a loose numbered list that starts above 1 with a nested bullet and a code block inside
/// an item, a task list, a quote over several lines, a four-backtick fence holding a three-backtick
/// one, a picture straight after text, a link to another thread, and a notice with bold marks.
extension DemoMac {
    static func markdownThread(endingAt now: Int64) -> [(ItemBody, Int64?, ItemExtras?)] {
        let m: Int64 = 60_000
        return [
            (.user(text: "Finish the session cache: make it survive a restart, then tell me what's left.", images: 0), now - 12 * m, nil),
            (.notice("**Compacted** the conversation so far: `96K` tokens freed."), now - 11 * m, nil),
            (.assistant(text: markdownAnswer, streaming: false), nil, nil),
            (.turnEnd(tookSecs: 318), now - 6 * m, nil),
        ]
    }

    /// The answer of `t-markdown`.
    static let markdownAnswer = """
    ---
    **Done**
    The session cache survives a restart: it's written to `cache/sessions.bin` on shutdown and read back on boot.

    **Still to do**
    Nothing.

    **Found**
    #128 is merged, so the old `SESSION_NO_CACHE` flag can go.

    ## What changed

    Steps 1 and 2 were done in [Cache the session lookups](trek://thread/t-parity). The rest:

    3. Write the cache on shutdown.

       - only entries read in the last hour
       - at most `10_000` of them
         - oldest dropped first

    4. Read it back on boot, before the first request:

       ```rust
       let cache = SessionCache::load(&path).unwrap_or_default();
       ```

    5. Drop an entry whose rotation counter moved.

    Left for the release:

    - [x] Tests for a rotated token
    - [x] A cold-start benchmark
    - [ ] A note in `CHANGELOG.md`

    > A cold cache after a deploy sent every request to Postgres at once.
    > p99 spiked for about a minute.
    > Now the first requests after a boot are served from the file.

    How the docs show the reload command:

    ````markdown
    Reload the cache with:

    ```sh
    trek cache reload
    ```
    ````

    The settings page after the change:
    ![Settings, after](docs/screens/settings-after.png)
    """
}

/// A demo thread holding the answer whose list items the iPhone cut short with "…" (2026-11-29,
/// `t-wrap`), word for word: bold lead-ins, nested bullets, a table, a picture, a long path.
extension DemoMac {
    static func wrapThread(endingAt now: Int64) -> [(ItemBody, Int64?, ItemExtras?)] {
        let m: Int64 = 60_000
        return [
            (.user(text: "Merge onboarding, then tell me where the release stands.", images: 0), now - 9 * m, nil),
            (.assistant(text: wrapAnswer, streaming: false), nil, nil),
            (.turnEnd(tookSecs: 1_412), now - 2 * m, nil),
        ]
    }

    static let wrapAnswer = """
    ---

    **Done**
    - **Onboarding is merged** (PR #117). It passed CI and the live checks on macOS, Windows and Linux. Measured on the same script before and after:

    | From first launch | Before | After |
    |---|---|---|
    | Screens to a ready composer | 10 | 2 |
    | Clicks to a ready composer | 9 | 1 |
    | Actions to a first answer | 11 | 3 |
    | Permission prompts on the way | one step listing 7 | 0 |

    ![After: one click to a ready composer](/private/tmp/claude-501/-Users-tobias-Library-Application-Support-dev-trek-Trek-worktrees-Trek-onboarding-a-composer-in-one/dfa05949-44c3-4132-afa5-f8d651758b2d/scratchpad/shots/after-02.png)

    - **Get started opens a thread** with the composer ready, on the best agent already signed in. With no agent signed in, a panel installs and signs in to Claude Code, or offers an API key, a local model or another agent instead. Set up first still walks the steps.
    - **Each permission is asked for when a feature first needs it,** with a one-line reason. The rest of setup is a checklist in Settings › Get Set Up.
    - **All six fixes from the benchmark are now merged:**
      - VoiceOver;
      - idle agents ending after 90 seconds;
      - Browser tab sleep;
      - design polish with the streaming CPU fix;
      - Trek's own agent recovering from empty replies;
      - onboarding.
    - **Release notes for 0.4.72 are drafted**, in the same style as the last ones:
      `/private/tmp/claude-501/-Users-tobias-Developer-Trek/67093110-58f4-4e94-bca8-42870f2520ff/scratchpad/notes-0.4.72.md`

    **Still to do**
    - **Release 0.4.72:** CI and the live checks are running on main now. When they pass, I'll start the release workflow, which takes about 45 minutes, and won't push to main while it runs.
    - **Your Trek updates itself after that.** A quick listen with VoiceOver on your own Trek would confirm the screen-reader work, which no one has heard speak yet.

    **Found**
    - **The real Claude Code install and sign-in was never run,** because it would have used your accounts. If `claude auth login` asks for a code to be pasted back, the panel stops and offers "Do it in a terminal".
    - **The "low contrast" fault on the Get started button wasn't real.** Measured from the pixels, it was already 7.64:1, and it's 7.51:1 now. The change is its size: as wide as the card row and 44 px tall.
    """
}
