// slow.so: a slower clock for everything on the desktop at once.
//
// A processor cannot draw this desktop sixty times a second, a graphics card can. So the film's
// desktop gets a clock that runs, say, sixteen times slower: compositor, island, terminals and
// the hand that presses the keys all read the same one, each sixtieth of a second lasts long
// enough to be drawn, and the recorder keeps every one of them. Played at sixty a second it is
// the desktop at its own speed. Nothing is made up between two pictures, and nothing is sped up
// against anything else.
//
//   gcc -O2 -shared -fPIC -o slow.so slow.c -ldl
//   SLOW_CLOCK=FILE LD_PRELOAD=slow.so PROGRAM
//
// FILE holds four numbers of 8 bytes that everybody maps (tests/dev/film/clock writes them):
//   real0, film0   the same moment on the machine's monotonic clock and on the film's, in ns
//   rate           how fast the film's clock runs, as a double: 1, or 0.0625
//   wall           what is added to the film's clock to get the time of day, in ns; 0: the machine's own
//
// What goes round libc (io_uring, a futex by its own hand) keeps the machine's time: Ghostty's cursor
// and a few waits that only end early. Nothing that moves on the screen does.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <semaphore.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/mman.h>
#include <sys/select.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/timerfd.h>
#include <time.h>
#include <unistd.h>

#define NS 1000000000LL
typedef struct { volatile int64_t turn, real0, film0; volatile double rate; volatile int64_t wall; } Clock;
static Clock *C;
#define REAL(ret, name, ...) static ret (*real)(__VA_ARGS__); if (!real) real = dlsym(RTLD_NEXT, name)

static int64_t ns(const struct timespec *t) { return t->tv_sec * NS + t->tv_nsec; }
static struct timespec ts(int64_t n) { if (n < 0) n = 0; return (struct timespec){n / NS, n % NS}; }
static int raw(clockid_t c, struct timespec *t) { REAL(int, "clock_gettime", clockid_t, struct timespec *); return real(c, t); }

__attribute__((constructor)) static void begin(void) {
  const char *f = getenv("SLOW_CLOCK"); int fd = f ? open(f, O_RDONLY | O_CLOEXEC) : -1;
  if (fd < 0) return;
  void *p = mmap(NULL, sizeof(Clock), PROT_READ, MAP_SHARED, fd, 0); close(fd);
  if (p != MAP_FAILED) C = p;
}
// The clock is only ever written as a whole: turn is odd while that happens.
static Clock now(void) {
  Clock c; int64_t a;
  do { a = C->turn; __sync_synchronize(); c = *(Clock *)C; __sync_synchronize(); } while ((a & 1) || a != C->turn);
  return c;
}
static int64_t film(const Clock *c, int64_t real) { return c->film0 + (int64_t)((double)(real - c->real0) * c->rate); }
static int64_t back(const Clock *c, int64_t f) { return c->real0 + (int64_t)((double)(f - c->film0) / c->rate); }
static int64_t longer(int64_t n) { if (!C || n <= 0) return n; Clock c = now(); double d = (double)n / c.rate; return d > 9e18 ? INT64_MAX : (int64_t)d; }
static int64_t here(void) { struct timespec t; raw(CLOCK_MONOTONIC, &t); return ns(&t); }
// A moment of the film, on whichever clock it was named, as the machine's own on the same clock.
// The time of day is some 1.7e18 ns and the time since the start is not: that tells them apart.
static struct timespec moment(const struct timespec *t) {
  Clock c = now(); int64_t n = ns(t);
  if (n < 1000000000 * NS) return ts(back(&c, n));
  struct timespec w; raw(CLOCK_REALTIME, &w);
  int64_t r = here(), wall = c.wall ? c.wall + film(&c, r) : ns(&w);
  return ts(ns(&w) + (int64_t)((double)(n - wall) / c.rate));
}

int clock_gettime(clockid_t id, struct timespec *t) {
  int r = raw(id, t);
  if (!C || r) return r;
  if (id == CLOCK_MONOTONIC || id == CLOCK_MONOTONIC_RAW || id == CLOCK_MONOTONIC_COARSE || id == CLOCK_BOOTTIME) {
    Clock c = now(); *t = ts(film(&c, here()));
  } else if (id == CLOCK_REALTIME || id == CLOCK_REALTIME_COARSE) {
    Clock c = now(); if (c.wall) *t = ts(c.wall + film(&c, here()));
  }
  return 0;
}
int gettimeofday(struct timeval *restrict v, void *restrict z) {
  struct timespec t; clock_gettime(CLOCK_REALTIME, &t); if (v) { v->tv_sec = t.tv_sec; v->tv_usec = t.tv_nsec / 1000; } return 0;
}
time_t time(time_t *o) { struct timespec t; clock_gettime(CLOCK_REALTIME, &t); if (o) *o = t.tv_sec; return t.tv_sec; }

int nanosleep(const struct timespec *a, struct timespec *b) {
  REAL(int, "nanosleep", const struct timespec *, struct timespec *);
  struct timespec t = ts(longer(ns(a))); return real(&t, b);
}
int clock_nanosleep(clockid_t id, int flags, const struct timespec *a, struct timespec *b) {
  REAL(int, "clock_nanosleep", clockid_t, int, const struct timespec *, struct timespec *);
  if (!C) return real(id, flags, a, b);
  struct timespec t = flags & TIMER_ABSTIME ? moment(a) : ts(longer(ns(a))); return real(id, flags, &t, b);
}
int usleep(useconds_t u) { struct timespec t = {u / 1000000, (u % 1000000) * 1000L}; return nanosleep(&t, NULL); }
unsigned sleep(unsigned s) { struct timespec t = {s, 0}; return nanosleep(&t, NULL) ? s : 0; }

int ppoll(struct pollfd *f, nfds_t n, const struct timespec *a, const sigset_t *s) {
  REAL(int, "ppoll", struct pollfd *, nfds_t, const struct timespec *, const sigset_t *);
  if (!a) return real(f, n, a, s);
  struct timespec t = ts(longer(ns(a))); return real(f, n, &t, s);
}
int poll(struct pollfd *f, nfds_t n, int ms) {
  if (ms < 0) return ppoll(f, n, NULL, NULL);
  struct timespec t = ts(ms * 1000000LL); return ppoll(f, n, &t, NULL);
}
static int wait_ms(int ms) { if (ms <= 0) return ms; int64_t n = longer(ms * 1000000LL) / 1000000; return n > 2000000000 ? 2000000000 : (int)n; }
int epoll_pwait(int e, struct epoll_event *v, int n, int ms, const sigset_t *s) {
  REAL(int, "epoll_pwait", int, struct epoll_event *, int, int, const sigset_t *); return real(e, v, n, wait_ms(ms), s);
}
int epoll_wait(int e, struct epoll_event *v, int n, int ms) { return epoll_pwait(e, v, n, ms, NULL); }
int epoll_pwait2(int e, struct epoll_event *v, int n, const struct timespec *a, const sigset_t *s) {
  REAL(int, "epoll_pwait2", int, struct epoll_event *, int, const struct timespec *, const sigset_t *);
  if (!a) return real(e, v, n, a, s);
  struct timespec t = ts(longer(ns(a))); return real(e, v, n, &t, s);
}
int pselect(int n, fd_set *r, fd_set *w, fd_set *x, const struct timespec *a, const sigset_t *s) {
  REAL(int, "pselect", int, fd_set *, fd_set *, fd_set *, const struct timespec *, const sigset_t *);
  if (!a) return real(n, r, w, x, a, s);
  struct timespec t = ts(longer(ns(a))); return real(n, r, w, x, &t, s);
}
int select(int n, fd_set *r, fd_set *w, fd_set *x, struct timeval *a) {
  if (!a) return pselect(n, r, w, x, NULL, NULL);
  struct timespec t = {a->tv_sec, a->tv_usec * 1000L}; return pselect(n, r, w, x, &t, NULL);
}

int timerfd_settime(int fd, int flags, const struct itimerspec *a, struct itimerspec *o) {
  REAL(int, "timerfd_settime", int, int, const struct itimerspec *, struct itimerspec *);
  if (!C) return real(fd, flags, a, o);
  struct itimerspec t = {ts(longer(ns(&a->it_interval))), {0, 0}};
  if (ns(&a->it_value)) {
    t.it_value = flags & TFD_TIMER_ABSTIME ? moment(&a->it_value) : ts(longer(ns(&a->it_value)));
    if (!ns(&t.it_value)) t.it_value.tv_nsec = 1; // nought would switch it off
  }
  return real(fd, flags, &t, o);
}
int timerfd_gettime(int fd, struct itimerspec *o) {
  REAL(int, "timerfd_gettime", int, struct itimerspec *);
  int r = real(fd, o);
  if (C && !r) { Clock c = now(); o->it_value = ts((int64_t)((double)ns(&o->it_value) * c.rate)); o->it_interval = ts((int64_t)((double)ns(&o->it_interval) * c.rate)); }
  return r;
}
int pthread_cond_timedwait(pthread_cond_t *restrict v, pthread_mutex_t *restrict m, const struct timespec *restrict a) {
  REAL(int, "pthread_cond_timedwait", pthread_cond_t *, pthread_mutex_t *, const struct timespec *);
  if (!C) return real(v, m, a);
  struct timespec t = moment(a); return real(v, m, &t);
}
int pthread_cond_clockwait(pthread_cond_t *restrict v, pthread_mutex_t *restrict m, clockid_t id, const struct timespec *restrict a) {
  REAL(int, "pthread_cond_clockwait", pthread_cond_t *, pthread_mutex_t *, clockid_t, const struct timespec *);
  if (!C) return real(v, m, id, a);
  struct timespec t = moment(a); return real(v, m, id, &t);
}
int sem_timedwait(sem_t *restrict s, const struct timespec *restrict a) {
  REAL(int, "sem_timedwait", sem_t *, const struct timespec *);
  if (!C) return real(s, a);
  struct timespec t = moment(a); return real(s, &t);
}

// A file put in its place gets the film's date: watari asks which is newer, the wallpaper or the wish
// for another theme. One that was dated on purpose keeps its date.
static void dated(const char *path) {
  struct stat s; struct timespec w;
  if (!C || stat(path, &s) || raw(CLOCK_REALTIME, &w)) return;
  int64_t age = ns(&w) - ns(&s.st_mtim);
  if (age < 0 || age > 5 * NS) return;
  struct timespec t[2]; clock_gettime(CLOCK_REALTIME, &t[0]); t[1] = t[0];
  utimensat(AT_FDCWD, path, t, 0);
}
int rename(const char *a, const char *b) {
  REAL(int, "rename", const char *, const char *);
  int r = real(a, b), e = errno; if (!r) dated(b); errno = e; return r;
}
