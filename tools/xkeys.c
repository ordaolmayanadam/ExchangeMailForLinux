// Real key presses for compose_probe's `keys` run: finds the X window with the given (UTF-8) title, gives it the focus and
// presses keys through XTEST, as a person at the keyboard would. Only for X11 (under WSLg: GDK_BACKEND=x11, XWayland).
//   gcc -O2 -o ~/.cache/postaci-target/xkeys tools/xkeys.c -lX11 -lXtst
//   xkeys "<window title>" type "merhaba dunya" key ctrl+a key ctrl+b key ctrl+Return close now
// `close now` is the desktop's close button (WM_DELETE_WINDOW).
// `type` takes lowercase letters, digits, spaces and , . ; @ - only. Exits 2 when the window is not found.
#include <X11/Xlib.h>
#include <X11/XKBlib.h>
#include <X11/extensions/XTest.h>
#include <X11/keysym.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

/// The window's UTF-8 title (_NET_WM_NAME) is `title`.
static int titled(Display *d, Window w, const char *title) {
    Atom net_name = XInternAtom(d, "_NET_WM_NAME", False), utf8 = XInternAtom(d, "UTF8_STRING", False);
    Atom type;
    int format;
    unsigned long count, after;
    unsigned char *value = NULL;
    int same = 0;
    if (XGetWindowProperty(d, w, net_name, 0, 1024, False, utf8, &type, &format, &count, &after, &value) == Success && value) {
        same = strlen(title) == count && memcmp(value, title, count) == 0;
        XFree(value);
    }
    return same;
}

static Window find(Display *d, Window w, const char *title) {
    if (titled(d, w, title)) return w;
    Window root, parent, *children = NULL;
    unsigned int count = 0;
    if (!XQueryTree(d, w, &root, &parent, &children, &count)) return 0;
    Window found = 0;
    for (unsigned int i = 0; i < count && !found; i++) found = find(d, children[i], title);
    if (children) XFree(children);
    return found;
}

static void press(Display *d, KeySym sym, int ctrl, int shift) {
    KeyCode code = XKeysymToKeycode(d, sym);
    if (!code) {
        fprintf(stderr, "no key for %lu\n", sym);
        return;
    }
    KeyCode c = XKeysymToKeycode(d, XK_Control_L), s = XKeysymToKeycode(d, XK_Shift_L);
    if (ctrl) XTestFakeKeyEvent(d, c, True, 0);
    if (shift) XTestFakeKeyEvent(d, s, True, 0);
    XTestFakeKeyEvent(d, code, True, 0);
    XTestFakeKeyEvent(d, code, False, 0);
    if (shift) XTestFakeKeyEvent(d, s, False, 0);
    if (ctrl) XTestFakeKeyEvent(d, c, False, 0);
    XFlush(d);
    usleep(40000);
}

static KeySym char_sym(char ch, int *shift) {
    *shift = 0;
    switch (ch) {
    case ' ': return XK_space;
    case ',': return XK_comma;
    case '.': return XK_period;
    case ';': return XK_semicolon;
    case '-': return XK_minus;
    case '@': *shift = 1; return XK_2;
    default: return (KeySym)(unsigned char)ch;
    }
}

int main(int argc, char **argv) {
    if (argc < 2) {
        fprintf(stderr, "usage: xkeys <title> (type <text> | key [ctrl+][shift+]<keysym>)...\n");
        return 1;
    }
    Display *d = XOpenDisplay(NULL);
    if (!d) return 1;
    Window w = 0;
    for (int i = 0; i < 50 && !w; i++) {
        w = find(d, DefaultRootWindow(d), argv[1]);
        if (!w) usleep(100000);
    }
    if (!w) {
        fprintf(stderr, "no window titled %s\n", argv[1]);
        return 2;
    }
    XRaiseWindow(d, w);
    XSetInputFocus(d, w, RevertToParent, CurrentTime);
    XSync(d, False);
    usleep(300000);
    for (int i = 2; i + 1 < argc; i += 2) {
        if (strcmp(argv[i], "type") == 0) {
            for (const char *p = argv[i + 1]; *p; p++) {
                int shift;
                KeySym sym = char_sym(*p, &shift);
                press(d, sym, 0, shift);
            }
        } else if (strcmp(argv[i], "close") == 0) {
            XEvent e;
            memset(&e, 0, sizeof e);
            e.xclient.type = ClientMessage;
            e.xclient.window = w;
            e.xclient.message_type = XInternAtom(d, "WM_PROTOCOLS", False);
            e.xclient.format = 32;
            e.xclient.data.l[0] = (long)XInternAtom(d, "WM_DELETE_WINDOW", False);
            e.xclient.data.l[1] = CurrentTime;
            XSendEvent(d, w, False, NoEventMask, &e);
            XFlush(d);
        } else if (strcmp(argv[i], "key") == 0) {
            const char *spec = argv[i + 1];
            int ctrl = 0, shift = 0;
            for (;;) {
                if (strncmp(spec, "ctrl+", 5) == 0) { ctrl = 1; spec += 5; }
                else if (strncmp(spec, "shift+", 6) == 0) { shift = 1; spec += 6; }
                else break;
            }
            KeySym sym = XStringToKeysym(spec);
            if (sym == NoSymbol) {
                fprintf(stderr, "unknown key %s\n", spec);
                return 1;
            }
            press(d, sym, ctrl, shift);
        }
        usleep(150000);
    }
    XCloseDisplay(d);
    return 0;
}
