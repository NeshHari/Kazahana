"""A lock program that waits for a word: on `lock` it locks at once, on `open` it unlocks. It draws nothing."""
import sys
from wire import Wire

w = Wire(wait=60)
manager = w.bind("ext_session_lock_manager_v1")
print("ready", flush=True)
for word in sys.stdin:
    if word.strip() == "lock":
        lock = w.new()
        w.send(manager, 1, lock)
        for obj, op, _ in w.events():
            if obj == lock and op == 0:
                print("locked", flush=True)
                break
    elif word.strip() == "open":
        w.send(lock, 2)  # unlock_and_destroy
        print("open", flush=True)
