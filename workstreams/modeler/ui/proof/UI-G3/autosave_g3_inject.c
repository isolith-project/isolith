/* UI-G3: XTEST injector for the autosave real-binary captures and the
 * kill -9 crash test.
 * Supports: move X Y | click X Y | wheel X Y up|down [ticks] | type TEXT
 *           | close
 * (type maps ASCII to keycodes; uppercase/symbols use Shift; close sends a
 * WM_DELETE_WINDOW ClientMessage, the window-manager close a user's titlebar
 * click produces - which is what egui reports as close_requested).
 * Same XTEST surface as every wave capture injector, and it focuses the
 * Isolith window first so typed text reaches the app. */
#include <X11/Xlib.h>
#include <X11/keysym.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <ctype.h>

extern int XTestFakeMotionEvent(Display *, int, int, int, unsigned long);
extern int XTestFakeButtonEvent(Display *, unsigned int, Bool, unsigned long);
extern int XTestFakeKeyEvent(Display *, unsigned int, Bool, unsigned long);

static int find_isolith(Display *d, Window w) {
    char *name = NULL;
    if (XFetchName(d, w, &name)) {
        int found = name && strstr(name, "Isolith") != NULL;
        XFree(name);
        if (found) return w;
    }
    Window r, parent, *kids = NULL;
    unsigned int n = 0;
    if (!XQueryTree(d, w, &r, &parent, &kids, &n)) return 0;
    int found = 0;
    for (unsigned int i = 0; i < n && !found; i++)
        found = find_isolith(d, kids[i]);
    if (kids) XFree(kids);
    return found;
}

static void tap_key(Display *d, KeySym sym) {
    KeyCode kc = XKeysymToKeycode(d, sym);
    XTestFakeKeyEvent(d, kc, True, 0);
    XTestFakeKeyEvent(d, kc, False, 0);
    XFlush(d);
    usleep(18000);
}

static void token_type(Display *d, const char *text) {
    const char *SHIFTED = "~!@#$%^&*()_+{}|:\"<>?";
    for (const char *p = text; *p; p++) {
        unsigned char c = (unsigned char)*p;
        int shifted = 0;
        KeySym sym = 0;
        if (isalpha((unsigned char)c)) {
            shifted = isupper((unsigned char)c);
            sym = (KeySym)(isupper((unsigned char)c) ? 'A' + (c - 'A') : 'a' + (c - 'a'));
        } else if (isdigit(c)) {
            sym = (KeySym)c;
        } else if (strchr(SHIFTED, c)) {
            shifted = 1;
            switch (c) {
                case '~': sym = XK_asciitilde; break;
                case '!': sym = XK_exclam; break;
                case '@': sym = XK_at; break;
                case '#': sym = XK_numbersign; break;
                case '$': sym = XK_dollar; break;
                case '%': sym = XK_percent; break;
                case '^': sym = XK_asciicircum; break;
                case '&': sym = XK_ampersand; break;
                case '*': sym = XK_asterisk; break;
                case '(': sym = XK_parenleft; break;
                case ')': sym = XK_parenright; break;
                case '_': sym = XK_underscore; break;
                case '+': sym = XK_plus; break;
                case '{': sym = XK_braceleft; break;
                case '}': sym = XK_braceright; break;
                case '|': sym = XK_bar; break;
                case ':': sym = XK_colon; break;
                case '"': sym = XK_quotedbl; break;
                case '<': sym = XK_less; break;
                case '>': sym = XK_greater; break;
                case '?': sym = XK_question; break;
                default: continue;
            }
        } else {
            switch (c) {
                case ' ': sym = XK_space; break;
                case '-': sym = XK_minus; break;
                case '_': sym = XK_underscore; break;
                case '=': sym = XK_equal; break;
                case '/': sym = XK_slash; break;
                case '\\': sym = XK_backslash; break;
                case ';': sym = XK_semicolon; break;
                case '\'': sym = XK_apostrophe; break;
                case ',': sym = XK_comma; break;
                case '.': sym = XK_period; break;
                case '[': sym = XK_bracketleft; break;
                case ']': sym = XK_bracketright; break;
                default: break;
            }
        }
        if (!sym) continue;
        if (shifted) {
            KeyCode shiftkc = XKeysymToKeycode(d, XK_Shift_L);
            XTestFakeKeyEvent(d, shiftkc, True, 0);
            tap_key(d, sym);
            XTestFakeKeyEvent(d, shiftkc, False, 0);
        } else {
            tap_key(d, sym);
        }
        XFlush(d);
        usleep(15000);
    }
}

static void send_wm_delete(Display *d, Window w) {
    Atom wm_protocols = XInternAtom(d, "WM_PROTOCOLS", False);
    Atom wm_delete = XInternAtom(d, "WM_DELETE_WINDOW", False);
    XEvent ev;
    memset(&ev, 0, sizeof(ev));
    ev.xclient.type = ClientMessage;
    ev.xclient.window = w;
    ev.xclient.message_type = wm_protocols;
    ev.xclient.format = 32;
    ev.xclient.data.l[0] = (long)wm_delete;
    ev.xclient.data.l[1] = CurrentTime;
    XSendEvent(d, w, False, NoEventMask, &ev);
    XFlush(d);
}

int main(int argc, char **argv) {
    if (argc < 3) {
        fprintf(stderr,
                "usage: %s DISPLAY move X Y | click X Y | wheel X Y up|down [ticks] | type TEXT | close\n",
                argv[0]);
        return 2;
    }
    Display *d = XOpenDisplay(argv[1]);
    if (!d) { fprintf(stderr, "inject: cannot open display %s\n", argv[1]); return 1; }
    int screen = DefaultScreen(d);
    Window root = DefaultRootWindow(d);
    Window app = 0;
    for (int i = 0; i < 120 && !app; i++) {
        app = find_isolith(d, root);
        if (!app) usleep(250000);
    }
    if (!app) { fprintf(stderr, "inject: Isolith window not found\n"); XCloseDisplay(d); return 1; }
    XSetInputFocus(d, app, RevertToPointerRoot, CurrentTime);
    XFlush(d);
    usleep(200000);
    const char *action = argv[2];
    if (strcmp(action, "move") == 0 && argc >= 5) {
        XTestFakeMotionEvent(d, screen, atoi(argv[3]), atoi(argv[4]), 0);
        XFlush(d);
        usleep(200000);
    } else if (strcmp(action, "click") == 0 && argc >= 5) {
        XTestFakeMotionEvent(d, screen, atoi(argv[3]), atoi(argv[4]), 0);
        XFlush(d);
        usleep(150000);
        XTestFakeButtonEvent(d, 1, True, 0);
        XFlush(d);
        usleep(80000);
        XTestFakeButtonEvent(d, 1, False, 0);
        XFlush(d);
        usleep(350000);
    } else if (strcmp(action, "wheel") == 0 && argc >= 6) {
        int x = atoi(argv[3]), y = atoi(argv[4]);
        int up = strcmp(argv[5], "up") == 0;
        int ticks = (argc >= 7) ? atoi(argv[6]) : 8;
        XTestFakeMotionEvent(d, screen, x, y, 0);
        XFlush(d);
        usleep(250000);
        for (int t = 0; t < ticks; t++) {
            XTestFakeButtonEvent(d, up ? 4 : 5, True, 0);
            XTestFakeButtonEvent(d, up ? 4 : 5, False, 0);
            XFlush(d);
            usleep(60000);
        }
        usleep(400000);
    } else if (strcmp(action, "type") == 0 && argc >= 4) {
        token_type(d, argv[3]);
    } else if (strcmp(action, "close") == 0) {
        send_wm_delete(d, app);
        usleep(200000);
    } else {
        fprintf(stderr, "bad action %s\n", action);
        XCloseDisplay(d);
        return 2;
    }
    XCloseDisplay(d);
    return 0;
}
