/* UI-H5B: XTEST injector for the tree-binding capture screenshots.
 * Supports: move X Y | click X Y | type TEXT | esc | ctrl-o
 * Same surface as every wave capture injector, with `ctrl-o` added: the doc
 * panel maps Ctrl+O to re-importing the committed demo STEP, which is the
 * "open a different document" half of the tree-binding acceptance. Finds and
 * focuses the Isolith window first. Built by capture_ui_h5b.sh, kept local to
 * this proof so the proof directory is self-contained. */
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
    usleep(20000);
}

static void ctrl_key(Display *d, KeySym sym) {
    KeyCode ctrl = XKeysymToKeycode(d, XK_Control_L);
    KeyCode kc = XKeysymToKeycode(d, sym);
    XTestFakeKeyEvent(d, ctrl, True, 0);
    XTestFakeKeyEvent(d, kc, True, 0);
    XTestFakeKeyEvent(d, kc, False, 0);
    XTestFakeKeyEvent(d, ctrl, False, 0);
    XFlush(d);
    usleep(300000);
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

int main(int argc, char **argv) {
    if (argc < 3) {
        fprintf(stderr, "usage: %s DISPLAY move X Y | click X Y | type TEXT | esc | ctrl-o\n", argv[0]);
        return 2;
    }
    if (argc < 4 && strcmp(argv[2], "esc") != 0 && strcmp(argv[2], "ctrl-o") != 0) {
        fprintf(stderr, "usage: %s DISPLAY move X Y | click X Y | type TEXT | esc | ctrl-o\n", argv[0]);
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
    } else if (strcmp(action, "type") == 0 && argc >= 4) {
        token_type(d, argv[3]);
    } else if (strcmp(action, "esc") == 0) {
        tap_key(d, XK_Escape);
    } else if (strcmp(action, "ctrl-o") == 0) {
        ctrl_key(d, XK_o);
    } else {
        fprintf(stderr, "bad action %s\n", action);
        XCloseDisplay(d);
        return 2;
    }
    XCloseDisplay(d);
    return 0;
}
