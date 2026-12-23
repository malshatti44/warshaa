#!/usr/bin/env python3
"""Wire the shared suite bar and start screen (shared/suite) into an app's interface crate.

Adds what is the same in all twelve apps, beside the assistant that tools/wire_ui.py wired: the
dependency, the module, the `suite` field. The calls that place the bar and the start screen, and
`suite_panel.rs` itself, are the app's own. Running it again changes nothing.

Usage: tools/wire_suite.py <app>...
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEP = 'warsha-suite = { path = "../../../../shared/suite" }\n'
NOT_WEB = '#[cfg(not(target_arch = "wasm32"))]\n'


def once(text, needle, new, what):
    assert text.count(needle) >= 1, f"{what}: {needle!r} not found"
    return text.replace(needle, new, 1)


def wire(app):
    crate = ROOT / "apps" / app / "crates" / "ui-egui"
    toml = crate / "Cargo.toml"
    s = toml.read_text(encoding="utf-8")
    if "warsha-suite" not in s:
        s = once(s, 'warsha-assistant = { path = "../../../../shared/assistant" }\n',
                 'warsha-assistant = { path = "../../../../shared/assistant" }\n'
                 "# …and the suite bar, the start screen and the links between the apps.\n" + DEP, app)
        toml.write_text(s, encoding="utf-8")
    lib = crate / "src" / "lib.rs"
    s = lib.read_text(encoding="utf-8")
    if "mod suite_panel;" in s:
        return
    s = once(s, NOT_WEB + "mod assistant_panel;\n", NOT_WEB + "mod assistant_panel;\n" + NOT_WEB + "mod suite_panel;\n", app)
    s = once(s, "pub use warsha_assistant;\n", "pub use warsha_assistant;\n" + NOT_WEB + "pub use warsha_suite;\n", app)
    field = re.search(r"( *)pub assistant: warsha_assistant::Assistant,\n", s)
    pad = field.group(1)
    s = s[:field.end()] + (f"{pad}/// Warsha suite: the bar, the start screen and the links to the other apps (off until the\n"
                           f"{pad}/// native window turns it on).\n{pad}{NOT_WEB}{pad}pub suite: warsha_suite::Suite,\n") + s[field.end():]
    init = re.search(r"( *)assistant: crate::assistant_panel::new\(\),\n", s)
    pad = init.group(1)
    s = s[:init.end()] + f'{pad}{NOT_WEB}{pad}suite: warsha_suite::Suite::new("{app}"),\n' + s[init.end():]
    lib.write_text(s, encoding="utf-8")
    print("wired", app)


for a in sys.argv[1:]:
    wire(a)
