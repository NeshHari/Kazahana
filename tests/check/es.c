// For w-es: Qt gets OpenGL ES 3.2, as it does from NVIDIA's driver, and not the desktop OpenGL that every other check draws with.
// Said to Qt itself, just before it connects to the desktop. Loaded with LD_PRELOAD; other programs do not notice.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>

void *wl_display_connect(const char *name) {
	static void *(*real)(const char *);
	if (!real) real = dlsym(RTLD_NEXT, "wl_display_connect");
	// QSurfaceFormat's constructor, setRenderableType, setVersion and setDefaultFormat.
	void (*make)(void *) = dlsym(RTLD_DEFAULT, "_ZN14QSurfaceFormatC1Ev");
	void (*type)(void *, int) = dlsym(RTLD_DEFAULT, "_ZN14QSurfaceFormat17setRenderableTypeENS_14RenderableTypeE");
	void (*version)(void *, int, int) = dlsym(RTLD_DEFAULT, "_ZN14QSurfaceFormat10setVersionEii");
	void (*use)(const void *) = dlsym(RTLD_DEFAULT, "_ZN14QSurfaceFormat16setDefaultFormatERKS_");
	if (make && type && version && use) {
		static void *format[8];
		make(format);
		type(format, 2);
		version(format, 3, 2);
		use(format);
		fprintf(stderr, "es: Qt is asked for OpenGL ES 3.2\n");
	}
	return real(name);
}
