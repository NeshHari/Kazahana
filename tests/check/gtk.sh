# What GTK programs need on the test desktop, for a check to read before it starts one: their settings in dconf, as on a
# real desktop. The session's bus finds dconf's service in share/. There is no portal here, so GTK 4 has to look by itself.
export ADW_DISABLE_PORTAL=1 GIO_EXTRA_MODULES=$tools/lib/gio/modules XDG_DATA_DIRS=$tools/share:${XDG_DATA_DIRS:-/usr/share}
GSETTINGS_SCHEMA_DIR=$(echo "$tools"/share/gsettings-schemas/gsettings-desktop-schemas-*/glib-2.0/schemas); export GSETTINGS_SCHEMA_DIR
