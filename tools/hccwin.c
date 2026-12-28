// Shows the frames of an image running tests/live/window.HC and sends it keyboard and mouse input.
//   usage: hccwin IMAGE
// The image writes 640x480 one-byte color indices per frame to fd 3 and reads 8-byte events from
// fd 4: {'K',scan code set 1 byte, 0...}, {'M',buttons,x lo,x hi,y lo,y hi,wheel,0} or {'Q'}, to
// save and exit. It writes the PC speaker's period to fd 5, 4 bytes in ticks of the PC's timer
// chip or 0 for silence, and keeps B:/Home in the folder that is fd 6: $HCC_HOME (empty: keep
// nothing), or hcc/home in $XDG_DATA_HOME or ~/.local/share.
// F11 switches full screen.
// HCCWIN_TEST=FILE.ppm types "hi", saves a frame to FILE.ppm and exits.
#include <SDL2/SDL.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#define W 640
#define H 480

static const uint32_t palette[16] = {  // gr_palette_std
  0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA,
  0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF};

static int in_fd;

// PS/2 scan code set 1, with 0xE000 for the keys that have the E0 prefix.
static int set1(SDL_Scancode s) {
  static const unsigned char letters[26] = {0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17,
    0x24, 0x25, 0x26, 0x32, 0x31, 0x18, 0x19, 0x10, 0x13, 0x1F, 0x14, 0x16, 0x2F, 0x11, 0x2D, 0x15,
    0x2C};
  if (s >= SDL_SCANCODE_A && s <= SDL_SCANCODE_Z) return letters[s - SDL_SCANCODE_A];
  if (s >= SDL_SCANCODE_1 && s <= SDL_SCANCODE_0) return 0x02 + (s - SDL_SCANCODE_1);
  // Keypad digits are always digits, as with Num Lock on.
  if (s >= SDL_SCANCODE_KP_1 && s <= SDL_SCANCODE_KP_0) return 0x02 + (s - SDL_SCANCODE_KP_1);
  if (s >= SDL_SCANCODE_F1 && s <= SDL_SCANCODE_F10) return 0x3B + (s - SDL_SCANCODE_F1);
  switch (s) {
    case SDL_SCANCODE_F12: return 0x58;
    case SDL_SCANCODE_KP_ENTER:
    case SDL_SCANCODE_RETURN: return 0x1C;
    case SDL_SCANCODE_KP_PLUS: return 0x4E;
    case SDL_SCANCODE_KP_MINUS: return 0x4A;
    case SDL_SCANCODE_KP_MULTIPLY: return 0x37;
    case SDL_SCANCODE_KP_DIVIDE: return 0x35;
    case SDL_SCANCODE_KP_PERIOD: return 0x34;
    case SDL_SCANCODE_NONUSBACKSLASH: return 0x56;  // <>| on ISO keyboards
    case SDL_SCANCODE_ESCAPE: return 0x01;
    case SDL_SCANCODE_BACKSPACE: return 0x0E;
    case SDL_SCANCODE_TAB: return 0x0F;
    case SDL_SCANCODE_SPACE: return 0x39;
    case SDL_SCANCODE_MINUS: return 0x0C;
    case SDL_SCANCODE_EQUALS: return 0x0D;
    case SDL_SCANCODE_LEFTBRACKET: return 0x1A;
    case SDL_SCANCODE_RIGHTBRACKET: return 0x1B;
    case SDL_SCANCODE_BACKSLASH: return 0x2B;
    case SDL_SCANCODE_SEMICOLON: return 0x27;
    case SDL_SCANCODE_APOSTROPHE: return 0x28;
    case SDL_SCANCODE_GRAVE: return 0x29;
    case SDL_SCANCODE_COMMA: return 0x33;
    case SDL_SCANCODE_PERIOD: return 0x34;
    case SDL_SCANCODE_SLASH: return 0x35;
    case SDL_SCANCODE_CAPSLOCK: return 0x3A;
    case SDL_SCANCODE_LSHIFT: return 0x2A;
    case SDL_SCANCODE_RSHIFT: return 0x36;
    case SDL_SCANCODE_LCTRL: return 0x1D;
    case SDL_SCANCODE_RCTRL: return 0xE01D;
    case SDL_SCANCODE_LALT: return 0x38;
    case SDL_SCANCODE_RALT: return 0xE038;
    case SDL_SCANCODE_LGUI: return 0xE05B;  // the pull-down menu
    case SDL_SCANCODE_RGUI: return 0xE05C;
    case SDL_SCANCODE_UP: return 0xE048;
    case SDL_SCANCODE_DOWN: return 0xE050;
    case SDL_SCANCODE_LEFT: return 0xE04B;
    case SDL_SCANCODE_RIGHT: return 0xE04D;
    case SDL_SCANCODE_HOME: return 0xE047;
    case SDL_SCANCODE_END: return 0xE04F;
    case SDL_SCANCODE_PAGEUP: return 0xE049;
    case SDL_SCANCODE_PAGEDOWN: return 0xE051;
    case SDL_SCANCODE_INSERT: return 0xE052;
    case SDL_SCANCODE_DELETE: return 0xE053;
    default: return 0;
  }
}

// Non-blocking: if the image stops reading, events are dropped, not waited for.
static void send_event(const unsigned char e[8]) {
  if (write(in_fd, e, 8) != 8) fprintf(stderr, "hccwin: event dropped\n");
}

static void send_key(int code, int up) {
  if (!code) return;
  if (code >> 8) send_event((unsigned char[8]){'K', 0xE0});
  send_event((unsigned char[8]){'K', (code & 0x7F) | (up ? 0x80 : 0)});
}

static int mouse_x, mouse_y, buttons;

static void send_mouse(int x, int y, int wheel) {
  mouse_x = x = x < 0 ? 0 : x >= W ? W - 1 : x;
  mouse_y = y = y < 0 ? 0 : y >= H ? H - 1 : y;
  send_event((unsigned char[8]){'M', buttons, x, x >> 8, y, y >> 8, wheel});
}

#define RATE 48000
#define TIMER_HZ 1201471.0  // TempleOS's SYS_TIMER_FREQ, so that Snd(60) is 440 Hz
#define OVERSAMPLE 8        // averages the square wave's edges, which would ring otherwise

static int spkr_fd;

// Runs on SDL's audio thread. Several periods may have come since the last buffer (sound effects
// sweep the pitch): spread them over this one.
static void audio(void *user, Uint8 *stream, int len) {
  static uint32_t period;
  static double phase, level;
  uint32_t next[64];
  int16_t *out = (int16_t *)stream;
  int n = len / 2, got = 0, at = 0;
  (void)user;
  ssize_t bytes = read(spkr_fd, next, sizeof next);
  if (bytes > 0) got = bytes / 4;
  for (int i = 0; i < n; i++) {
    while (at < got && i >= at * n / got) period = next[at++];
    // Above 20 kHz nothing would be heard but aliases.
    int on = period > TIMER_HZ / 20000;
    level += ((on ? 1 : 0) - level) * 0.02;  // a short ramp: no click at a note's ends
    double sum = 0;
    static uint32_t last = 1;
    if (on) last = period;
    for (int k = 0; k < OVERSAMPLE; k++) {
      phase += TIMER_HZ / last / RATE / OVERSAMPLE;
      phase -= (int)phase;
      sum += phase < 0.5 ? 1 : -1;
    }
    out[i] = level < 0.001 ? 0 : sum / OVERSAMPLE * level * 3500;
  }
}

// Opens the folder that keeps B:/Home, making it first. -1: keep nothing.
static int open_home(void) {
  char path[4096];
  const char *p = getenv("HCC_HOME"), *base;
  int n;
  if (p) n = snprintf(path, sizeof path, "%s", p);
  else if ((base = getenv("XDG_DATA_HOME")) && *base) n = snprintf(path, sizeof path, "%s/hcc/home", base);
  else if ((base = getenv("HOME")) && *base) n = snprintf(path, sizeof path, "%s/.local/share/hcc/home", base);
  else return -1;
  if (n <= 0 || n >= (int)sizeof path) return -1;
  for (char *s = path + 1; *s; s++)
    if (*s == '/') { *s = 0; mkdir(path, 0755); *s = '/'; }
  mkdir(path, 0755);
  int fd = open(path, O_RDONLY | O_DIRECTORY);
  if (fd < 0) fprintf(stderr, "hccwin: %s: %s; changes will not be kept\n", path, strerror(errno));
  return fd;
}

int main(int argc, char **argv) {
  if (argc != 2) { fprintf(stderr, "usage: hccwin IMAGE\n"); return 2; }
  int out[2], in[2], spkr[2], home = open_home();
  if (pipe(out) || pipe(in) || pipe(spkr)) { perror("pipe"); return 1; }
  signal(SIGPIPE, SIG_IGN);
  pid_t pid = fork();
  if (pid < 0) { perror("fork"); return 1; }
  if (!pid) {
    // Move the ends above 6 first, so dup2() cannot overwrite one of them.
    int fds[4] = {out[1], in[0], spkr[1], home};
    for (int i = 0; i < 4; i++) fds[i] = fcntl(fds[i], F_DUPFD, 20);
    for (int fd = 3; fd < 20; fd++) close(fd);
    for (int i = 0; i < 4; i++)
      if (fds[i] >= 0) { dup2(fds[i], 3 + i); close(fds[i]); }
    setsid();  // Ctrl-C in the terminal is for this window, which tells the image to save
    execl(argv[1], argv[1], (char *)NULL);
    perror(argv[1]);
    _exit(127);
  }
  close(out[1]); close(in[0]);
  if (home >= 0) close(home);
  // The write end does not block either: without audio nobody reads.
  fcntl(spkr[0], F_SETFL, O_NONBLOCK);
  fcntl(spkr[1], F_SETFL, O_NONBLOCK);
  close(spkr[1]);
  spkr_fd = spkr[0];
  in_fd = in[1];
  fcntl(in_fd, F_SETFL, O_NONBLOCK);

  const char *test = getenv("HCCWIN_TEST");
  if (SDL_Init(SDL_INIT_VIDEO)) { fprintf(stderr, "SDL: %s\n", SDL_GetError()); return 1; }
  SDL_Window *win = SDL_CreateWindow("TempleOS", SDL_WINDOWPOS_CENTERED, SDL_WINDOWPOS_CENTERED,
                                     W * 2, H * 2, SDL_WINDOW_RESIZABLE);
  SDL_Renderer *ren = win ? SDL_CreateRenderer(win, -1, 0) : NULL;
  SDL_Texture *tex = ren ? SDL_CreateTexture(ren, SDL_PIXELFORMAT_ARGB8888,
                                             SDL_TEXTUREACCESS_STREAMING, W, H) : NULL;
  if (!tex) { fprintf(stderr, "SDL: %s\n", SDL_GetError()); return 1; }
  SDL_RenderSetLogicalSize(ren, W, H);  // also scales the mouse events' coordinates
  SDL_RenderSetIntegerScale(ren, SDL_TRUE);  // every pixel the same size
  SDL_SetWindowMinimumSize(win, W, H);
  SDL_ShowCursor(SDL_DISABLE);  // TempleOS draws its own
  SDL_AudioSpec want = {.freq = RATE, .format = AUDIO_S16SYS, .channels = 1, .samples = 512, .callback = audio};
  SDL_AudioDeviceID dev = 0;
  if (SDL_InitSubSystem(SDL_INIT_AUDIO) || !(dev = SDL_OpenAudioDevice(NULL, 0, &want, NULL, 0)))
    fprintf(stderr, "hccwin: no sound: %s\n", SDL_GetError());
  else
    SDL_PauseAudioDevice(dev, 0);

  static unsigned char frame[W * H];
  static uint32_t pixels[W * H];
  size_t have = 0;
  int frames = 0, quit = 0, status = 0;
  while (!quit) {
    SDL_Event ev;
    while (SDL_PollEvent(&ev)) {
      if (ev.type == SDL_QUIT) quit = 1;
      else if (ev.type == SDL_KEYDOWN && ev.key.keysym.scancode == SDL_SCANCODE_F11) {
        if (!ev.key.repeat)
          SDL_SetWindowFullscreen(win, SDL_GetWindowFlags(win) & SDL_WINDOW_FULLSCREEN_DESKTOP
                                           ? 0 : SDL_WINDOW_FULLSCREEN_DESKTOP);
      } else if (ev.type == SDL_KEYDOWN || ev.type == SDL_KEYUP)
        send_key(set1(ev.key.keysym.scancode), ev.type == SDL_KEYUP);
      else if (ev.type == SDL_MOUSEMOTION)
        send_mouse(ev.motion.x, ev.motion.y, 0);
      else if (ev.type == SDL_MOUSEBUTTONDOWN || ev.type == SDL_MOUSEBUTTONUP) {
        int bit = ev.button.button == SDL_BUTTON_LEFT ? 1 : ev.button.button == SDL_BUTTON_RIGHT ? 2 : 0;
        if (ev.type == SDL_MOUSEBUTTONDOWN) buttons |= bit; else buttons &= ~bit;
        send_mouse(ev.button.x, ev.button.y, 0);
      } else if (ev.type == SDL_MOUSEWHEEL)
        send_mouse(mouse_x, mouse_y, -ev.wheel.y);  // down is positive, as from a PS/2 mouse
    }
    struct pollfd p = {out[0], POLLIN, 0};
    if (poll(&p, 1, 10) <= 0) continue;
    ssize_t n = read(out[0], frame + have, sizeof frame - have);
    if (n <= 0) break;  // the image ended
    have += n;
    if (have < sizeof frame) continue;
    have = 0;
    for (int i = 0; i < W * H; i++) pixels[i] = 0xFF000000 | palette[frame[i] & 15];
    SDL_UpdateTexture(tex, NULL, pixels, W * 4);
    SDL_RenderClear(ren);
    SDL_RenderCopy(ren, tex, NULL, NULL);
    SDL_RenderPresent(ren);
    frames++;
    if (test && frames == 15) {
      send_key(0x23, 0); send_key(0x23, 1); send_key(0x17, 0); send_key(0x17, 1);
    }
    if (test && frames == 30) {
      FILE *f = fopen(test, "wb");
      if (!f) { perror(test); status = 1; break; }
      fprintf(f, "P6\n%d %d\n255\n", W, H);
      for (int i = 0; i < W * H; i++)
        for (int s = 16; s >= 0; s -= 8) fputc(pixels[i] >> s & 255, f);
      fclose(f);
      quit = 1;
    }
  }
  if (!quit) { fprintf(stderr, "hccwin: the image ended\n"); status = 1; }
  // Let the image save B:/Home. It may be writing a frame: read on until it ends, for 5 s at most.
  if (quit) {
    SDL_HideWindow(win);
    send_event((unsigned char[8]){'Q'});
    Uint32 end = SDL_GetTicks() + 5000;
    struct pollfd p = {out[0], POLLIN, 0};
    while (SDL_GetTicks() < end && (poll(&p, 1, 100) <= 0 || read(out[0], frame, sizeof frame) > 0)) {}
  }
  kill(pid, SIGKILL);
  waitpid(pid, NULL, 0);
  SDL_Quit();
  return status;
}
