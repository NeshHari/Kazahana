"""Asks for the lock while someone else has it, and when it is refused asks Minato to open it."""
from wire import Wire

w = Wire()
manager, lock, said = w.bind("ext_session_lock_manager_v1"), w.new(), []
w.send(manager, 1, lock)
for obj, op, _ in w.events():
    if obj == lock:
        said.append("locked" if op == 0 else "refused")
        w.send(lock, 2)  # unlock_and_destroy
    elif obj == 1 and op == 0:
        said.append("then thrown out")
        break
print(", ".join(said))
