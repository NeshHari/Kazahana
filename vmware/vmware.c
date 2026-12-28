// A fix for Hyprland and the login screen on VMware's virtual graphics (vmwgfx),
// where they otherwise stay black. "setup.sh vmware" builds it, and LD_PRELOAD
// loads it into them. Minato does not need it.
#include <errno.h>
#include <stdint.h>
#include <sys/ioctl.h>

// From the kernel's drm.h and vmwgfx_drm.h, so that it builds without those headers.
struct gem_close { uint32_t handle, pad; };
struct vmw_surface { int32_t sid; uint32_t type; };

// Replaces libdrm's function. vmwgfx hands out surfaces where other drivers hand
// out GEM buffers, and closing a surface takes a different ioctl.
int drmCloseBufferHandle(int fd, uint32_t handle) {
	struct gem_close gem = { handle, 0 };
	int r;
	// DRM_IOCTL_GEM_CLOSE
	do r = ioctl(fd, _IOW('d', 0x09, struct gem_close), &gem); while (r == -1 && (errno == EINTR || errno == EAGAIN));
	if (r == -1 && errno == EINVAL) {
		struct vmw_surface s = { (int32_t)handle, 0 };
		// DRM_COMMAND_BASE + DRM_VMW_UNREF_SURFACE
		r = ioctl(fd, _IOW('d', 0x40 + 10, struct vmw_surface), &s);
	}
	return r == -1 ? -errno : 0;
}
