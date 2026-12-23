// Shows the frames of an image running tests/live/window.HC and sends it keyboard and mouse input.
//   usage: hccwin IMAGE
// The image writes 640x480 one-byte color indices per frame to fd 3 and reads 8-byte events from
// fd 4: {'K',scan code set 1 byte, 0...} or {'M',buttons,x lo,x hi,y lo,y hi,0,0}.
// HCCWIN_TEST=FILE.ppm types "hi", saves a frame to FILE.ppm and exits.
#include <SDL2/SDL.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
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
  if (s >= SDL_SCANCODE_F1 && s <= SDL_SCANCODE_F10) return 0x3B + (s - SDL_SCANCODE_F1);
  switch (s) {
    case SDL_SCANCODE_RETURN: return 0x1C;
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

int main(int argc, char **argv) {
  if (argc != 2) { fprintf(stderr, "usage: hccwin IMAGE\n"); return 2; }
  int out[2], in[2];
  if (pipe(out) || pipe(in)) { perror("pipe"); return 1; }
  signal(SIGPIPE, SIG_IGN);
  pid_t pid = fork();
  if (pid < 0) { perror("fork"); return 1; }
  if (!pid) {
    // Move the ends above 4 first, so dup2() cannot overwrite one of them.
    int o = fcntl(out[1], F_DUPFD, 10), i = fcntl(in[0], F_DUPFD, 10);
    close(out[0]); close(out[1]); close(in[0]); close(in[1]);
    dup2(o, 3); dup2(i, 4); close(o); close(i);
    execl(argv[1], argv[1], (char *)NULL);
    perror(argv[1]);
    _exit(127);
  }
  close(out[1]); close(in[0]);
  in_fd = in[1];
  fcntl(in_fd, F_SETFL, O_NONBLOCK);

  const char *test = getenv("HCCWIN_TEST");
  if (SDL_Init(SDL_INIT_VIDEO)) { fprintf(stderr, "SDL: %s\n", SDL_GetError()); return 1; }
  SDL_Window *win = SDL_CreateWindow("hcc", SDL_WINDOWPOS_CENTERED, SDL_WINDOWPOS_CENTERED,
                                     W * 2, H * 2, SDL_WINDOW_RESIZABLE);
  SDL_Renderer *ren = win ? SDL_CreateRenderer(win, -1, 0) : NULL;
  SDL_Texture *tex = ren ? SDL_CreateTexture(ren, SDL_PIXELFORMAT_ARGB8888,
                                             SDL_TEXTUREACCESS_STREAMING, W, H) : NULL;
  if (!tex) { fprintf(stderr, "SDL: %s\n", SDL_GetError()); return 1; }
  SDL_RenderSetLogicalSize(ren, W, H);  // also scales mouse coordinates

  static unsigned char frame[W * H];
  static uint32_t pixels[W * H];
  size_t have = 0;
  int frames = 0, quit = 0, status = 0;
  while (!quit) {
    SDL_Event ev;
    while (SDL_PollEvent(&ev)) {
      if (ev.type == SDL_QUIT) quit = 1;
      else if (ev.type == SDL_KEYDOWN || ev.type == SDL_KEYUP)
        send_key(set1(ev.key.keysym.scancode), ev.type == SDL_KEYUP);
      else if (ev.type == SDL_MOUSEMOTION || ev.type == SDL_MOUSEBUTTONDOWN ||
               ev.type == SDL_MOUSEBUTTONUP) {
        int x, y, wx, wy;
        float lx, ly;
        Uint32 b = SDL_GetMouseState(&wx, &wy);
        SDL_RenderWindowToLogical(ren, wx, wy, &lx, &ly);
        x = lx < 0 ? 0 : lx >= W ? W - 1 : (int)lx;
        y = ly < 0 ? 0 : ly >= H ? H - 1 : (int)ly;
        int buttons = !!(b & SDL_BUTTON_LMASK) | !!(b & SDL_BUTTON_RMASK) << 1;
        send_event((unsigned char[8]){'M', buttons, x, x >> 8, y, y >> 8});
      }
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
  kill(pid, SIGKILL);
  SDL_Quit();
  return status;
}
