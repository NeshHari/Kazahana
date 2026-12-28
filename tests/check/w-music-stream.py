"""A program that plays a tone and can pause like a player or a browser: its stream stays, but is not active.
SIGUSR1 pauses, SIGUSR2 goes on. For w-music. The structures are from pipewire/stream.h, as in suikin/src/pipewire.rs."""
import ctypes as c, math, signal, struct

P = c.c_void_p
class Chunk(c.Structure): _fields_ = [("offset", c.c_uint32), ("size", c.c_uint32), ("stride", c.c_int32), ("flags", c.c_int32)]
class Data(c.Structure): _fields_ = [("kind", c.c_uint32), ("flags", c.c_uint32), ("fd", c.c_int64), ("offset", c.c_uint32), ("size", c.c_uint32), ("data", P), ("chunk", c.POINTER(Chunk))]
class Spa(c.Structure): _fields_ = [("metas", c.c_uint32), ("n", c.c_uint32), ("meta", P), ("datas", c.POINTER(Data))]
class Buffer(c.Structure): _fields_ = [("buffer", c.POINTER(Spa)), ("user", P), ("size", c.c_uint64), ("requested", c.c_uint64), ("time", c.c_uint64)]
Process = c.CFUNCTYPE(None, P)
class Events(c.Structure): _fields_ = [("version", c.c_uint32), *((n, P) for n in "abcdefg"), ("process", Process), *((n, P) for n in "hij")]

lib = c.CDLL("libpipewire-0.3.so.0")
for name, gives, takes in [("pw_init", None, [P, P]), ("pw_properties_new_string", P, [c.c_char_p]), ("pw_thread_loop_new", P, [c.c_char_p, P]), ("pw_thread_loop_get_loop", P, [P]),
                           ("pw_thread_loop_start", c.c_int, [P]), ("pw_thread_loop_lock", None, [P]), ("pw_thread_loop_unlock", None, [P]), ("pw_stream_new_simple", P, [P, c.c_char_p, P, P, P]),
                           ("pw_stream_connect", c.c_int, [P, c.c_int, c.c_uint32, c.c_int, P, c.c_uint32]), ("pw_stream_set_active", c.c_int, [P, c.c_bool]),
                           ("pw_stream_dequeue_buffer", c.POINTER(Buffer), [P]), ("pw_stream_queue_buffer", c.c_int, [P, c.POINTER(Buffer)])]:
    f = getattr(lib, name); f.restype, f.argtypes = gives, takes

at = 0
def process(_):
    global at
    b = lib.pw_stream_dequeue_buffer(stream)
    if not b: return
    d = b[0].buffer[0].datas[0]; n = min(d.size // 4, b[0].requested or 1024)
    c.memmove(d.data, struct.pack(f"{n}f", *(0.4 * math.sin((at + i) * 2 * math.pi * 330 / 48000) for i in range(n))), n * 4); at += n
    d.chunk[0] = Chunk(0, n * 4, 4, 0); lib.pw_stream_queue_buffer(stream, b)

lib.pw_init(None, None)
events = Events(version=2, process=Process(process)); loop = lib.pw_thread_loop_new(b"film", None)
stream = lib.pw_stream_new_simple(lib.pw_thread_loop_get_loop(loop), b"film", lib.pw_properties_new_string(b"{ node.name=film media.type=Audio media.category=Playback }"), c.byref(events), None)
one = lambda key, kind, value: [key, 0, 4, kind, value, 0]
body = [0x40003, 3, *one(1, 3, 1), *one(2, 3, 1), *one(0x10001, 3, 0x11b), *one(0x10003, 4, 48000), *one(0x10004, 4, 1)]
form = struct.pack(f"{len(body) + 2}I", len(body) * 4, 15, *body); forms = (P * 1)(c.cast(form, P))
assert lib.pw_stream_connect(stream, 1, 0xffffffff, 1 | 4, forms, 1) >= 0 and lib.pw_thread_loop_start(loop) >= 0
signals = {signal.SIGUSR1: False, signal.SIGUSR2: True, signal.SIGTERM: None}
signal.pthread_sigmask(signal.SIG_BLOCK, signals)
while (on := signals[signal.sigwait(signals)]) is not None:
    lib.pw_thread_loop_lock(loop); lib.pw_stream_set_active(stream, on); lib.pw_thread_loop_unlock(loop)
