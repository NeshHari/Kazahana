# demo-radios: Wi-Fi and Bluetooth for a machine without them

A virtual machine has only a wired connection, so the island's Connections widget has
nothing to show. This simulates three Wi-Fi networks and three Bluetooth devices to
try it with. It is only for virtual machines, and `setup.sh` never runs it.

```sh
tests/dev/radios/demo-radios get      # once: what it needs, from Arch, and Bumble from GitHub
tests/dev/radios/demo-radios up       # until "down" or the next start
tests/dev/radios/demo-radios up always   # and again after each start, until "down"
tests/dev/radios/demo-radios down     # removes everything "up" made
tests/dev/radios/demo-radios status
```

**The networks, with their passwords, are in [`networks.conf`](networks.conf).** Both are
made up for this. The devices are in the list `DEVICES` in [`devices.py`](devices.py).

What is real: NetworkManager, wpa_supplicant, BlueZ, the kernel's Wi-Fi and Bluetooth,
the scanning, the passwords, the addresses given out, the pairing and its keys.
What is simulated: the radios. For Wi-Fi these are the kernel's own `mac80211_hwsim`, with
`hostapd` as access points in a network namespace. For Bluetooth it is an adapter in the
kernel's `hci_vhci`, with devices by [Bumble](https://github.com/google/bumble).

- The networks lead nowhere: they give an address, but no route and no DNS. All traffic
  still goes over the cable, and nothing outside the machine can reach them.
- The devices are Bluetooth Low Energy. The headphones play nothing, and the mouse
  never moves.
- The island looks for Bluetooth once, when it first needs it. If it found none before `up`,
  `up` restarts the island, once.
- `down` and a reboot also forget the networks joined and the devices paired meanwhile.
- `get` leaves its packages installed, and Bumble in `lib/` beside this.
