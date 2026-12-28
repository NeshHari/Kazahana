import Quickshell.Io

// A file that is read again whenever it changes. Quickshell ignores a reload while
// it is still reading, so a change at that moment would be missed. Here it is
// remembered, and the file is read once more.
FileView {
	id: root
	property bool reading: true
	property bool again: false
	watchChanges: true
	printErrors: false
	onFileChanged: look()
	onLoaded: done()
	onLoadFailed: done()
	onSaved: done()
	onSaveFailed: done()
	function look() {
		if (reading) { again = true; return; }
		reading = true;
		reload();
	}
	// Quickshell counts as reading until this signal handler has returned.
	function done() { Qt.callLater(root.free); }
	function free() {
		reading = false;
		if (again) { again = false; look(); }
	}
}
