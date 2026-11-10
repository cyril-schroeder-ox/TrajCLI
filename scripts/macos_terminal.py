"""macOS Terminal appearance API, shared by the launcher and optional companion.

Remote titles are data. Neither titles nor terminal contents enter script source.
The companion only reads tab identities/titles, never screen text/history.
"""

import ctypes as C
import ctypes.util
import json
import subprocess
import sys

FONT_NAME = "ProteinViewGeometryFineDots-Regular"
FITTED_SIZES = (6, 8, 12, 14, 16, 18)
FONT_NAME_12 = "ProteinViewGeometryFineDots12-Regular"
MANAGED_FONT_NAMES = ("ProteinViewGeometry-Regular", FONT_NAME) + tuple(
    f"ProteinViewGeometryFineDots{size}-Regular" for size in FITTED_SIZES
)


def font_for_size(size):
    return f"ProteinViewGeometryFineDots{size}-Regular" if size in FITTED_SIZES else FONT_NAME

SCRIPT = r"""
on run argv
    set targetTTY to item 1 of argv
    if application "Terminal" is not running then
        if (count of argv) is greater than or equal to 4 then return "missing"
        error "Terminal is not running."
    end if
    tell application "Terminal"
        repeat with w in windows
            repeat with t in tabs of w
                set matchesWindow to true
                if (count of argv) is greater than or equal to 4 then set matchesWindow to (id of w as text) is item 4 of argv
                if (tty of t is targetTTY) and matchesWindow then
                    if (count of argv) is 1 then
                        return (font name of t) & linefeed & (font size of t as text)
                    end if
                    set requestedFont to item 2 of argv
                    set requestedSize to item 3 of argv
                    if (count of argv) is 5 then
                        if (font name of t) is not in __MANAGED_FONTS__ then return "unchanged"
                        set requestedFont to item 3 of argv
                        set requestedSize to item 5 of argv
                    end if
                    set oldFont to font name of t
                    set oldSize to font size of t
                    -- A tab's current settings can be an anonymous, private
                    -- profile (not a member of settings sets). Snapshot the
                    -- named shared profiles as scalar values instead of keeping
                    -- a reference that follows the tab's changing settings.
                    set sharedFonts to {}
                    repeat with p in settings sets
                        set end of sharedFonts to {name of p as text, font name of p as text, font size of p as integer}
                    end repeat
                    try
                        set font name of t to requestedFont
                        set font size of t to (requestedSize as integer)
                        repeat with saved in sharedFonts
                            set p to settings set (item 1 of saved)
                            if (font name of p is not item 2 of saved) or (font size of p is not item 3 of saved) then
                                error "Terminal would change a shared profile; font switching was undone."
                            end if
                        end repeat
                    on error messageText number messageNumber
                        try
                            repeat with saved in sharedFonts
                                set p to settings set (item 1 of saved)
                                if font name of p is not item 2 of saved then set font name of p to item 2 of saved
                                if font size of p is not item 3 of saved then set font size of p to item 3 of saved
                            end repeat
                            set font name of t to oldFont
                            set font size of t to oldSize
                        end try
                        error messageText number messageNumber
                    end try
                    return font name of t
                end if
            end repeat
        end repeat
    end tell
    if (count of argv) is greater than or equal to 4 then return "missing"
    error "Cannot find the Terminal tab for this TTY. Run the wrapper locally in macOS Terminal."
end run
"""

SCRIPT = SCRIPT.replace("__MANAGED_FONTS__", "{" + ", ".join(json.dumps(name) for name in MANAGED_FONT_NAMES) + "}")


def font_available(font_name=FONT_NAME):
    if sys.platform != "darwin":
        raise RuntimeError(
            "This optional helper is for macOS; run proteinview-md normally on Linux."
        )
    cf = C.CDLL(ctypes.util.find_library("CoreFoundation"))
    ct = C.CDLL(ctypes.util.find_library("CoreText"))
    cf.CFStringCreateWithCString.argtypes = [C.c_void_p, C.c_char_p, C.c_uint32]
    cf.CFStringCreateWithCString.restype = C.c_void_p
    cf.CFStringGetCString.argtypes = [C.c_void_p, C.c_char_p, C.c_long, C.c_uint32]
    cf.CFStringGetCString.restype = C.c_bool
    cf.CFRelease.argtypes = [C.c_void_p]
    ct.CTFontCreateWithName.argtypes = [C.c_void_p, C.c_double, C.c_void_p]
    ct.CTFontCreateWithName.restype = C.c_void_p
    ct.CTFontCopyPostScriptName.argtypes = [C.c_void_p]
    ct.CTFontCopyPostScriptName.restype = C.c_void_p
    name = cf.CFStringCreateWithCString(None, font_name.encode(), 0x08000100)
    font = ct.CTFontCreateWithName(name, 12, None)
    actual = ct.CTFontCopyPostScriptName(font)
    buffer = C.create_string_buffer(1024)
    cf.CFStringGetCString(actual, buffer, len(buffer), 0x08000100)
    for obj in (actual, font, name):
        cf.CFRelease(obj)
    return buffer.value.decode() == font_name


def register_fonts(paths):
    """Register owned files persistently for this user, without Font Book UI.

    CoreText's persistent scope is documented in the macOS SDK. Registration
    applies only to the caller's account; it does not edit terminal profiles.
    """
    if sys.platform != "darwin":
        raise RuntimeError("Native font registration requires macOS")
    cf = C.CDLL(ctypes.util.find_library("CoreFoundation"))
    ct = C.CDLL(ctypes.util.find_library("CoreText"))
    cf.CFURLCreateFromFileSystemRepresentation.argtypes = [C.c_void_p, C.c_char_p, C.c_long, C.c_bool]
    cf.CFURLCreateFromFileSystemRepresentation.restype = C.c_void_p
    cf.CFErrorGetCode.argtypes = [C.c_void_p]
    cf.CFErrorGetCode.restype = C.c_long
    cf.CFRelease.argtypes = [C.c_void_p]
    ct.CTFontManagerRegisterFontsForURL.argtypes = [C.c_void_p, C.c_uint32, C.POINTER(C.c_void_p)]
    ct.CTFontManagerRegisterFontsForURL.restype = C.c_bool
    for path in paths:
        if font_available(path.stem):
            continue
        encoded = str(path.resolve()).encode("utf8")
        url = cf.CFURLCreateFromFileSystemRepresentation(None, encoded, len(encoded), False)
        if not url:
            raise RuntimeError("Cannot create font file URL: " + str(path))
        error = C.c_void_p()
        try:
            if not ct.CTFontManagerRegisterFontsForURL(url, 2, C.byref(error)):
                code = cf.CFErrorGetCode(error) if error else "unknown"
                raise RuntimeError(f"Cannot register {path.name}: CoreText error {code}")
        finally:
            if error:
                cf.CFRelease(error)
            cf.CFRelease(url)
        if not font_available(path.stem):
            raise RuntimeError("CoreText did not resolve the installed font: " + path.name)


def terminal(*args):
    result = subprocess.run(
        ["/usr/bin/osascript", "-e", SCRIPT, "--", *args],
        text=True,
        check=False,
        capture_output=True,
        timeout=5,
    )
    if result.returncode:
        raise RuntimeError(result.stderr.strip())
    return result.stdout.rstrip("\n")


TABS_SCRIPT = r"""
const app = Application('com.apple.Terminal');
if (!app.running()) {
    JSON.stringify([]);
} else {
    JSON.stringify(app.windows().flatMap(function (w) {
        const selected = w.selectedTab().tty();
        return w.tabs().map(function (t) {
            const current = t.tty() === selected;
            return {window: w.id(), tty: t.tty(), selected: current,
                    title: current ? w.name() : t.customTitle(), font: t.fontName(), size: t.fontSize()};
        });
    }));
}
"""


def terminal_tabs():
    result = subprocess.run(
        ["/usr/bin/osascript", "-l", "JavaScript", "-e", TABS_SCRIPT],
        text=True,
        check=False,
        capture_output=True,
        timeout=5,
    )
    if result.returncode:
        raise RuntimeError(result.stderr.strip())
    records = json.loads(result.stdout)
    if not isinstance(records, list):
        raise RuntimeError("Invalid Terminal window response")  # noqa: TRY004 - backend protocol failure
    return records
