import QtQuick
import qs.door

// The bird's world. It is in its own file so that Door can load it with a Loader, and
// an error in there cannot stop the lock from starting. The import is needed:
// without one Quickshell does not find the files beside Scene.
Scene { }
