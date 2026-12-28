# Made-up connections, for the tests: a NetworkManager with Wi-Fi, a cable and two
# VPNs, a BlueZ with devices near and far, and a UPower with a battery, on a bus of
# their own. Quickshell and the real nmcli work against it.   links.py DIR
# tests/check/links-bus starts and stops it, and says what DIR holds.
# LINKS=full (the default): everything. LINKS=wired: a cable, and no Wi-Fi card, no
# Bluetooth, no VPN, no battery. LINKS=empty: Wi-Fi and Bluetooth are switched off.
# SIGUSR1 plugs in the cable, beside the Wi-Fi.
import os, random, signal, sys, time, traceback, uuid, dbus, dbus.service
from dbus.lowlevel import ErrorMessage, MethodCallMessage, MethodReturnMessage, SignalMessage
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

DIR, WORLD = sys.argv[1], os.environ.get('LINKS') or 'full'
# LINKS_SLOW=3: everything takes three times as long, which leaves time to cancel.
SLOW = float(os.environ.get('LINKS_SLOW') or 1)
if WORLD not in ('full', 'empty', 'wired'): sys.exit(f'LINKS={WORLD}: full, empty or wired')

# Name, protection, strength, MHz, kbit/s when connected, network, saved.
NETWORKS = [('Harbour', 'wpa-psk', 86, 5180, 866700, '192.168.1', True), ('Harbour', 'wpa-psk', 61, 2437, 144400, '192.168.1', True),
    ('Harbour Guest', 'open', 71, 5180, 433300, '192.168.7', False), ('Lighthouse', 'wpa-psk', 64, 5500, 433300, '192.168.2', False),
    ('Café Nord', 'sae', 52, 2412, 144400, '10.20.0', True), ('FRITZ!Box 7590 KL', 'wpa-psk', 38, 2462, 144400, '192.168.178', False),
    ('Campus', 'wpa-eap', 33, 5240, 433300, '172.16.4', False), ('Printer-5F', 'open', 17, 2437, 65000, '192.168.223', False)]
FAR = [('Grandma', 'wpa-psk')]                    # saved, but not in range
PASSWORD = 'correct horse'                        # of every network that has one
# Name, icon, address, paired, connected, battery while connected.
BLUETOOTH = [('WH-1000XM5', 'audio-headset', '14:3F:A6:10:22:01', True, True, 72), ('MX Master 3S', 'input-mouse', 'D4:9A:20:10:22:02', True, True, 34),
    ('Keychron K3', 'input-keyboard', 'DC:2C:26:10:22:03', True, False, None), ('Pixel 9', 'phone', 'B0:D5:FB:10:22:04', True, False, None),
    ('JBL Flip 6', 'audio-card', '2C:FD:B4:10:22:05', False, False, 58), ('Living Room TV', 'video-display', '64:E7:D8:10:22:06', False, False, None),
    (None, None, '5A:81:0C:10:22:07', False, False, None), (None, 'input-mouse', '5A:81:0C:10:22:08', False, False, None)]
REFUSES, OUT_OF_REACH = 'Living Room TV', 'Pixel 9'
# LINKS_HARD=1: what goes wrong while pairing, a name that would be a command if a shell read it, and a Wi-Fi profile
# that is not called as its network. "Boo" beeps for somebody else's pairing meanwhile.
HARD = bool(os.environ.get('LINKS_HARD'))
WANTS_CODE, VANISHES, LETS_GO, NEVER_ENDS, HOSTILE = 'Old Keypad', 'Shy Speaker', 'Fickle Mouse', 'Slow Lamp', '$(touch /tmp/x) <b>Boo</b>; --help'
if HARD: BLUETOOTH[4:] = [(n, i, f'5A:81:0C:10:23:{k:02X}', False, False, None) for k, (n, i) in enumerate([(WANTS_CODE, 'input-keyboard'), (VANISHES, 'audio-card'),
    (LETS_GO, 'input-mouse'), (NEVER_ENDS, 'audio-card'), (HOSTILE, 'audio-card'), (REFUSES, 'video-display')])]
BATTERY = dict(Percentage=63.0, State=2, TimeToEmpty=11400, Capacity=91.0, EnergyRate=9.4, Energy=29.77, EnergyFull=47.25, EnergyFullDesign=51.92,
    Type=2, PowerSupply=True, IsPresent=True, IsRechargeable=True, IconName='battery-good-symbolic', Voltage=11.6, Technology=1, HasHistory=True)

NM = 'org.freedesktop.NetworkManager'; NMP = '/org/freedesktop/NetworkManager'; SETTINGS = NMP + '/Settings'
DEV, WIFI, WIRED, AP, ACTIVE, IP4, SAVED, VPN = (NM + '.' + n for n in
    ('Device', 'Device.Wireless', 'Device.Wired', 'AccessPoint', 'Connection.Active', 'IP4Config', 'Settings.Connection', 'VPN.Connection'))
ADAPTER, DEVICE, POWER = 'org.bluez.Adapter1', 'org.bluez.Device1', 'org.bluez.Battery1'; AGENTS, AGENT = 'org.bluez.AgentManager1', 'org.bluez.Agent1'; HCI = '/org/bluez/hci0'
UP = 'org.freedesktop.UPower'; UPP = '/org/freedesktop/UPower'
PROPS, MANAGER = 'org.freedesktop.DBus.Properties', 'org.freedesktop.DBus.ObjectManager'

# Every property with its D-Bus type. Those without a value get an empty one.
TYPES = {i: dict(p.split(':') for p in t.split()) for i, t in {
    NM: 'Devices:ao AllDevices:ao Checkpoints:ao NetworkingEnabled:b WirelessEnabled:b WirelessHardwareEnabled:b WwanEnabled:b WwanHardwareEnabled:b WimaxEnabled:b '
        'WimaxHardwareEnabled:b RadioFlags:u ActiveConnections:ao PrimaryConnection:o PrimaryConnectionType:s Metered:u ActivatingConnection:o Startup:b Version:s '
        'VersionInfo:au Capabilities:au State:u Connectivity:u ConnectivityCheckAvailable:b ConnectivityCheckEnabled:b ConnectivityCheckUri:s GlobalDnsConfiguration:a{sv}',
    DEV: 'Udi:s Path:s Interface:s IpInterface:s Driver:s DriverVersion:s FirmwareVersion:s Capabilities:u Ip4Address:u State:u StateReason:(uu) ActiveConnection:o Ip4Config:o '
         'Dhcp4Config:o Ip6Config:o Dhcp6Config:o Managed:b Autoconnect:b FirmwareMissing:b NmPluginMissing:b DeviceType:u AvailableConnections:ao PhysicalPortId:s Mtu:u '
         'Metered:u LldpNeighbors:aa{sv} Real:b Ip4Connectivity:u Ip6Connectivity:u InterfaceFlags:u HwAddress:s Ports:ao',
    WIFI: 'HwAddress:s PermHwAddress:s Mode:u Bitrate:u AccessPoints:ao ActiveAccessPoint:o WirelessCapabilities:u LastScan:x',
    WIRED: 'HwAddress:s PermHwAddress:s Speed:u S390Subchannels:as Carrier:b',
    DEV + '.Loopback': '', DEV + '.WireGuard': 'PublicKey:ay ListenPort:q FwMark:u',
    DEV + '.Tun': 'Owner:x Group:x Mode:s NoPi:b VnetHdr:b MultiQueue:b HwAddress:s',
    AP: 'Flags:u WpaFlags:u RsnFlags:u Ssid:ay Frequency:u HwAddress:s Mode:u MaxBitrate:u Bandwidth:u Strength:y LastSeen:i',
    ACTIVE: 'Connection:o SpecificObject:o Id:s Uuid:s Type:s Devices:ao State:u StateFlags:u Default:b Ip4Config:o Dhcp4Config:o Default6:b Ip6Config:o Dhcp6Config:o Vpn:b '
            'Controller:o Master:o',
    VPN: 'VpnState:u Banner:s',
    IP4: 'Addresses:aau AddressData:aa{sv} Gateway:s Routes:aau RouteData:aa{sv} Nameservers:au NameserverData:aa{sv} Domains:as Searches:as DnsOptions:as DnsPriority:i '
         'WinsServers:au WinsServerData:as',
    NM + '.Settings': 'Connections:ao Hostname:s CanModify:b VersionId:t', SAVED: 'Unsaved:b Flags:u Filename:s', NM + '.AgentManager': '',
    ADAPTER: 'Address:s AddressType:s Name:s Alias:s Class:u Powered:b PowerState:s Discoverable:b DiscoverableTimeout:u Pairable:b PairableTimeout:u Discovering:b UUIDs:as '
             'Modalias:s Roles:as',
    DEVICE: 'Address:s AddressType:s Name:s Alias:s Icon:s Paired:b Bonded:b Trusted:b Blocked:b LegacyPairing:b Connected:b UUIDs:as Adapter:o ServicesResolved:b WakeAllowed:b '
            'RSSI:n',
    POWER: 'Percentage:y Source:s', AGENTS: '',
    UP: 'DaemonVersion:s OnBattery:b LidIsClosed:b LidIsPresent:b',
    UP + '.Device': 'NativePath:s Vendor:s Model:s Serial:s UpdateTime:t Type:u PowerSupply:b HasHistory:b HasStatistics:b Online:b Energy:d EnergyEmpty:d EnergyFull:d '
                    'EnergyFullDesign:d EnergyRate:d Voltage:d ChargeCycles:i Luminosity:d TimeToEmpty:x TimeToFull:x Percentage:d Temperature:d IsPresent:b State:u '
                    'IsRechargeable:b Capacity:d Technology:u WarningLevel:u BatteryLevel:u IconName:s'}.items()}


# --- The bus: objects, their interfaces and properties, and the methods on them.
DBusGMainLoop(set_as_default=True)
bus = dbus.bus.BusConnection('unix:path=' + os.path.join(DIR, 'bus'))
objects, methods, writes = {}, {}, {}
SIMPLE = dict(s=dbus.String, o=dbus.ObjectPath, b=dbus.Boolean, u=dbus.UInt32, i=dbus.Int32, y=dbus.Byte, x=dbus.Int64, t=dbus.UInt64, d=dbus.Double, n=dbus.Int16, q=dbus.UInt16)
class Refuse(Exception): pass                     # (name of the error, message)

def typed(sig, v):
    if sig[0] == '(': return dbus.Struct([typed(s, x) for s, x in zip(sig[1:-1], v)])
    if sig[:2] == 'a{': return dbus.Dictionary(v, signature=sig[2:-1])
    return dbus.Array(v, signature=sig[1:]) if sig[0] == 'a' else SIMPLE[sig](v)
def on_wire(iface, props): return dbus.Dictionary({n: typed(TYPES[iface][n], v) for n, v in props.items()}, signature='sv')
def asked(words):
    with open(os.path.join(DIR, 'asked'), 'a') as f: f.write(words + '\n')
def later(seconds, do, *args): GLib.timeout_add(int(seconds * SLOW * 1000), lambda: do(*args) and False)
def tell(path, iface, name, sig='', *args):
    m = SignalMessage(path, iface, name); m.append(*args, signature=sig); bus.send_message(m)
def manager(path): return '/' if path.startswith('/org/bluez') else None if path.startswith(UPP) else '/org/freedesktop'

def add(path, ifaces):
    """A new object, or more interfaces on an existing one. A property given as None is left out."""
    empty = lambda sig: '/' if sig == 'o' else '' if sig == 's' else (0, 0) if sig[0] == '(' else [] if sig[0] == 'a' else 0
    new = {i: {n: given.get(n, empty(sig)) for n, sig in TYPES[i].items() if given.get(n, 0) is not None} for i, given in ifaces.items()}
    objects.setdefault(path, {}).update(new)
    if manager(path): tell(manager(path), MANAGER, 'InterfacesAdded', 'oa{sa{sv}}', path, {i: on_wire(i, p) for i, p in new.items()})
    return path
def remove(path, *ifaces):
    gone = list(ifaces) or list(objects[path])
    for i in gone: del objects[path][i]
    if not objects[path]: del objects[path]
    if manager(path): tell(manager(path), MANAGER, 'InterfacesRemoved', 'oas', path, gone)
def change(path, iface, **new):
    has = objects[path][iface]; new = {n: v for n, v in new.items() if has.get(n) != v}
    has.update(new)
    if new: tell(path, PROPS, 'PropertiesChanged', 'sa{sv}as', iface, on_wire(iface, new), [])
def having(iface): return [p for p, i in objects.items() if iface in i]
def new_path(kind, count={}): count[kind] = count.get(kind, 0) + 1; return f'{NMP}/{kind}/{count[kind]}'

def method(iface, name, takes='', gives='', slow=False):
    """The decorated function answers NAME: with its return value or, if slow, by calling answer() later."""
    return lambda f: methods.setdefault((iface, name), (takes, gives, slow, f)) and f
def writable(iface, *names):
    return lambda f: [writes.setdefault((iface, n), f) for n in names] and f

@method(PROPS, 'Get', 'ss', 'v')
def get(path, iface, name):
    try: return typed(TYPES[iface][name], objects[path][iface][name])
    except KeyError: raise Refuse('org.freedesktop.DBus.Error.InvalidArgs', f'No such property {iface}.{name}')
@method(PROPS, 'GetAll', 's', 'a{sv}')
def get_all(path, iface):
    if iface not in objects.get(path, {}): raise Refuse('org.freedesktop.DBus.Error.InvalidArgs', f'No such interface {iface}')
    return on_wire(iface, objects[path][iface])
@method(PROPS, 'Set', 'ssv')
def set_(path, iface, name, value):
    if iface not in objects.get(path, {}) or (iface, name) not in writes: raise Refuse('org.freedesktop.DBus.Error.PropertyReadOnly', f'Not to be written: {iface}.{name}')
    writes[iface, name](path, name, SIMPLE[TYPES[iface][name]](value))
@method(MANAGER, 'GetManagedObjects', '', 'a{oa{sa{sv}}}')
def managed(path): return {p: {i: on_wire(i, props) for i, props in ifaces.items()} for p, ifaces in objects.items() if manager(p) == path}
@method('org.freedesktop.DBus.Peer', 'Ping')
def ping(path): pass
@method('org.freedesktop.DBus.Introspectable', 'Introspect', '', 's')
def introspect(path):
    out = ['<node>']; own = objects.get(path, {})
    for i in [*own, PROPS, 'org.freedesktop.DBus.Introspectable'] + ([MANAGER] if path in ('/', '/org/freedesktop') else []):
        out += [f'<interface name="{i}">'] + [f'<property name="{n}" type="{TYPES[i][n]}" access="{"readwrite" if (i, n) in writes else "read"}"/>' for n in own.get(i, ())]
        for (j, name), (takes, gives, *_) in methods.items():
            if i == j: out += [f'<method name="{name}">', *(f'<arg type="{t}" direction="{d}"/>' for d, s in (('in', takes), ('out', gives)) for t in dbus.Signature(s)), '</method>']
        out.append('</interface>')
    base = path.rstrip('/') + '/'
    return ''.join(out + [f'<node name="{n}"/>' for n in sorted({p[len(base):].split('/')[0] for p in objects if p.startswith(base)})] + ['</node>'])

asker = ''                                        # the bus name of the current caller
def asker_is(program):
    try:
        pid = bus.call_blocking('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'GetConnectionUnixProcessID', 's', [asker])
        with open(f'/proc/{pid}/cmdline', 'rb') as f: return program in os.path.basename(f.read().split(b'\0')[0].decode())
    except (OSError, dbus.DBusException): return False
def on_message(_, m):
    global asker
    if not isinstance(m, MethodCallMessage): return
    asker = str(m.get_sender())
    path, iface, name = str(m.get_path()), str(m.get_interface()), str(m.get_member())
    def answer(*values, error=None):
        if error: print('refused:', path, iface, name, '-', *error.args, flush=True)      # never the arguments: a password may be among them
        if m.get_no_reply(): return
        if error: r = ErrorMessage(m, *error.args)
        else: r = MethodReturnMessage(m); r.append(*values, signature=gives)
        bus.send_message(r)
    takes, gives, slow, do = methods.get((iface, name), ('', '', False, None))
    try:
        if not do or iface in TYPES and iface not in objects.get(path, {}): raise Refuse('org.freedesktop.DBus.Error.UnknownMethod', f'links.py does not know {iface}.{name} at {path}')
        if m.get_signature() != takes: raise Refuse('org.freedesktop.DBus.Error.InvalidArgs', f'{name} takes ({takes}), not ({m.get_signature()})')
        if slow: do(path, answer, *m.get_args_list()); return
        got = do(path, *m.get_args_list())
        answer(*(() if not gives else got if isinstance(got, tuple) else (got,)))
    except Refuse as e: answer(error=e)
    except Exception as e:
        traceback.print_exc()
        answer(error=Refuse('org.freedesktop.DBus.Error.Failed', f'links.py broke: {type(e).__name__}'))


# --- NetworkManager.
saved, secrets, runs = {}, {}, {}                 # profile -> settings; profile -> whether its password is right; active connection -> its cleanup
ETH0 = WLAN0 = None
def dev(path): return objects[path][DEV]
def name_of(profile): return str(saved[profile]['connection']['id'])
def kind_of(profile): return str(saved[profile]['connection']['type'])
def ssid_of(profile): return bytes(saved[profile].get('802-11-wireless', {}).get('ssid', b''))
def in_range(profile): return [a for a in having(AP) if bytes(objects[a][AP]['Ssid']) == ssid_of(profile)]
def network(ssid): return next(n for n in NETWORKS if n[0].encode() == ssid)

def save(name, kind, settings=(), right=True, flags=0, used=None):
    path = new_path('Settings')
    saved[path] = {'connection': {'id': name, 'uuid': str(uuid.uuid5(uuid.NAMESPACE_DNS, path + name)), 'type': kind}, 'ipv4': {'method': 'auto'}, 'ipv6': {'method': 'auto'}, **dict(settings)}
    if used is not None: saved[path]['connection']['timestamp'] = dbus.UInt64(time.time() - used)
    secrets[path] = right
    add(path, {SAVED: dict(Flags=flags, Unsaved=bool(flags), Filename=('/run' if flags else '/etc') + f'/NetworkManager/system-connections/{name}.nmconnection')})
    tell(SETTINGS, NM + '.Settings', 'NewConnection', 'o', path)
    return path
def save_wifi(ssid, security, **more):
    wifi = {'802-11-wireless': {'ssid': dbus.Array(ssid.encode(), signature='y'), 'mode': 'infrastructure'}}
    if security != 'open': wifi['802-11-wireless-security'] = {'key-mgmt': security}
    return save(ssid, '802-11-wireless', wifi, **more)

def refresh():
    """Updates the properties that are derived from the existing objects."""
    for d in having(DEV):
        fits = [p for p in saved if dev(d)['State'] >= 30 and (d == WLAN0 and in_range(p) or d == ETH0 and kind_of(p) == '802-3-ethernet'
            or saved[p]['connection'].get('interface-name') == dev(d)['Interface'])]
        change(d, DEV, AvailableConnections=fits)
    if WLAN0: change(WLAN0, WIFI, AccessPoints=having(AP))
    on = having(ACTIVE); lines = [a for a in on if objects[a][ACTIVE]['Type'] in ('802-11-wireless', '802-3-ethernet')]
    main = next((a for a in lines if objects[a][ACTIVE]['State'] == 2), '/'); busy = next((a for a in lines if objects[a][ACTIVE]['State'] == 1), '/')
    for a in lines: change(a, ACTIVE, Default=a == main)
    before = objects[NMP][NM]['State']
    change(SETTINGS, NM + '.Settings', Connections=list(saved))
    change(NMP, NM, Devices=having(DEV), AllDevices=having(DEV), ActiveConnections=on, PrimaryConnection=main, PrimaryConnectionType=objects[main][ACTIVE]['Type'] if main != '/' else '',
        ActivatingConnection=busy, State=70 if main != '/' else 40 if busy != '/' else 20, Connectivity=4 if main != '/' else 1)
    if objects[NMP][NM]['State'] != before: tell(NMP, NM, 'StateChanged', 'u', objects[NMP][NM]['State'])

def add_device(name, kind, ifaces, state=30, flags=0x10003, mac='', **more):
    path = new_path('Devices')
    add(path, {DEV: dict(Udi='/sys/devices/virtual/net/' + name, Interface=name, IpInterface=name, State=state, StateReason=(state, 0), Managed=True, Autoconnect=True, DeviceType=kind, Mtu=1500, Real=True,
        InterfaceFlags=flags, HwAddress=mac, Capabilities=1, **more), **ifaces})
    tell(NMP, NM, 'DeviceAdded', 'o', path)
    return path
def device_state(d, state, reason=0):
    old = dev(d)['State']
    if state == old: return
    change(d, DEV, State=state, StateReason=(state, reason)); tell(d, DEV, 'StateChanged', 'uuu', state, old, reason)
def active_state(a, state, reason=1):
    if objects[a][ACTIVE]['State'] == state: return
    change(a, ACTIVE, State=state); tell(a, ACTIVE, 'StateChanged', 'uu', state, reason)
    if VPN in objects[a]:
        word = {1: 3, 2: 5, 4: 7}.get(state, 3); change(a, VPN, VpnState=word); tell(a, VPN, 'VpnStateChanged', 'uu', word, reason)
def add_address(d, a, address, width, gateway=''):
    number = lambda ip: int.from_bytes(map(int, ip.split('.')), 'little') if ip else 0
    ip = add(new_path('IP4Config'), {IP4: dict(AddressData=[{'address': address, 'prefix': dbus.UInt32(width)}], Addresses=[[number(address), width, number(gateway)]], Gateway=gateway,
        NameserverData=[{'address': gateway}] if gateway else [], Nameservers=[number(gateway)] if gateway else [])})
    if d: change(d, DEV, Ip4Config=ip)
    change(a, ACTIVE, Ip4Config=ip)

def activate(profile, d, ap='/', extra=(), base=()):
    """The active connection exists at once; the device takes 0.7 s to reach it, or fails."""
    c = saved[profile]['connection']
    a = add(new_path('ActiveConnection'), {ACTIVE: dict(Connection=profile, SpecificObject=ap, Id=c['id'], Uuid=c['uuid'], Type=c['type'], Devices=[d] if d else list(base), State=1, Vpn=c['type'] == 'vpn'), **dict(extra)})
    if d:
        if dev(d)['ActiveConnection'] != '/': drop(d, 60)
        change(d, DEV, ActiveConnection=a)
        device_state(d, 40); refresh()
        for n, state in enumerate((50, 60, 70)):
            if state < 70 or secrets[profile]: later(0.15 * (n + 1), lambda state=state: a in objects and 40 <= dev(d)['State'] < state and device_state(d, state))
        later(0.7, arrive if secrets[profile] else fail, d, a)
    return a
def arrive(d, a):
    if a not in objects or dev(d)['ActiveConnection'] != a or dev(d)['State'] == 100: return
    profile = objects[a][ACTIVE]['Connection']
    if d == WLAN0:
        near = max(in_range(profile), key=lambda p: objects[p][AP]['Strength']); net = next(n for n in NETWORKS if n[3] == objects[near][AP]['Frequency'] and n[0].encode() == ssid_of(profile))
        change(d, WIFI, ActiveAccessPoint=near, Bitrate=net[4]); change(a, ACTIVE, SpecificObject=near)
        add_address(d, a, net[5] + '.23', 24, net[5] + '.1')
    elif d == ETH0: add_address(d, a, '10.0.0.5', 24, '10.0.0.1')
    else: add_address(d, a, '10.8.0.2', 24)
    saved[profile]['connection']['timestamp'] = dbus.UInt64(time.time())
    device_state(d, 100); active_state(a, 2); refresh()
def fail(d, a):
    """A wrong password: first the device reports the reason, then the connection ends."""
    if a not in objects or dev(d)['ActiveConnection'] != a: return
    device_state(d, 120, 7); active_state(a, 4, 3)
    later(0.05, lambda: a in objects and drop(d, 0)); later(0.5, autoconnect)
def drop(d, reason, to=30):
    """Disconnects a device. It drops the connection first and announces it afterwards, like the real one."""
    a = dev(d)['ActiveConnection']
    if a != '/':
        if dev(d)['State'] < 110 and to == 30: device_state(d, 110, reason); active_state(a, 3, 2 if reason == 39 else 0)
        change(d, DEV, ActiveConnection='/', Ip4Config='/')
        if d == WLAN0: change(d, WIFI, ActiveAccessPoint='/', Bitrate=0)
    device_state(d, to, reason)
    if a != '/': finish(a, 2 if reason == 39 else 3)
    if dev(d)['Interface'] == 'wg0': remove_device(d)
    refresh()
def finish(a, reason):
    active_state(a, 4, reason)
    if objects[a][ACTIVE]['Ip4Config'] != '/': remove(objects[a][ACTIVE]['Ip4Config'])
    remove(a)
    if a in runs: runs.pop(a)()
    for v in having(VPN):                         # a VPN ends with the connection it went through
        if objects[v][ACTIVE]['SpecificObject'] == a: finish(v, 3)
def remove_device(d): tell(NMP, NM, 'DeviceRemoved', 'o', d); remove(d)
def autoconnect():
    """Connects to the most recently used network in range whose password was right."""
    if WLAN0 and dev(WLAN0)['State'] == 30 and dev(WLAN0)['Autoconnect']:
        best = max((p for p in dev(WLAN0)['AvailableConnections'] if secrets[p] and 'timestamp' in saved[p]['connection']), key=lambda p: saved[p]['connection']['timestamp'], default=None)
        if best: activate(best, WLAN0)

def vpn(profile):
    if any(objects[a][ACTIVE]['Connection'] == profile for a in having(ACTIVE)): raise Refuse(NM + '.ConnectionAlreadyActive', 'It is on already')
    if kind_of(profile) == 'wireguard': return activate(profile, add_device('wg0', 29, {DEV + '.WireGuard': {}}, flags=3))
    base = objects[NMP][NM]['PrimaryConnection']
    if base == '/': raise Refuse(NM + '.UnknownConnection', 'Could not find source connection.')
    a = activate(profile, None, base, {VPN: dict(VpnState=3)}, objects[base][ACTIVE]['Devices'])
    def on():
        if a not in objects: return
        add_address(None, a, '10.66.0.14', 24); d, _ = always_on('tun0', 16, {DEV + '.Tun': dict(Owner=-1, Group=-1, Mode='tun')}, 'tun', '10.66.0.14', 24)
        t = dev(d)['ActiveConnection']; p = objects[t][ACTIVE]['Connection']
        def off(): finish(t, 3); remove_device(d); forget(p)
        runs[a] = off
        saved[profile]['connection']['timestamp'] = dbus.UInt64(time.time()); active_state(a, 2); refresh()
    later(0.7, on); refresh()
    return a
def always_on(name, kind, ifaces, word, address, width):
    """A device that is always connected: lo, or the tun of a VPN. NetworkManager lists a connection for it too."""
    d = add_device(name, kind, ifaces, 100, 3); p = save(name, word, {word: {}, 'ipv4': {'method': 'manual'}}, flags=1)
    saved[p]['connection']['interface-name'] = name
    a = add(new_path('ActiveConnection'), {ACTIVE: dict(Connection=p, Id=name, Uuid=saved[p]['connection']['uuid'], Type=word, Devices=[d], State=2)})
    change(d, DEV, ActiveConnection=a); add_address(d, a, address, width)
    return d, a
def forget(profile):
    del saved[profile], secrets[profile]
    tell(profile, SAVED, 'Removed'); tell(SETTINGS, NM + '.Settings', 'ConnectionRemoved', 'o', profile); refresh(); remove(profile)

def take_password(settings, security):
    """Takes the password out of the settings: right, wrong, none or bad (NetworkManager would reject it)."""
    group = settings.get('802-11-wireless-security', {}); psk = group.pop('psk', None)
    if psk is None: return 'none'
    if security != 'sae' and not (8 <= len(str(psk).encode()) <= 63 or len(psk) == 64): return 'bad'
    return 'right' if psk == PASSWORD else 'wrong'
BAD = Refuse(NM + '.Settings.Connection.InvalidProperty', '802-11-wireless-security.psk: property is invalid')

@method(NM, 'GetDevices', '', 'ao')
def _(path): return having(DEV)
@method(NM, 'GetAllDevices', '', 'ao')
def _(path): return having(DEV)
@method(NM, 'GetPermissions', '', 'a{ss}')
def _(path): return {NM + '.' + p: 'yes' for p in ('network-control', 'enable-disable-wifi', 'settings.modify.system', 'settings.modify.own', 'wifi.scan')}
@method(NM, 'CheckConnectivity', '', 'u')
def _(path): return objects[NMP][NM]['Connectivity']
@method(NM, 'ActivateConnection', 'ooo', 'o')
def _(path, profile, d, ap):
    if profile not in saved: raise Refuse(NM + '.UnknownConnection', 'Connection does not exist.')
    if kind_of(profile) in ('vpn', 'wireguard'): asked(f'nm vpn {name_of(profile)} on'); return vpn(profile)
    asked('nm connect ' + name_of(profile))
    d = d if d != '/' else WLAN0 if ssid_of(profile) else ETH0
    if d not in objects or profile not in dev(d)['AvailableConnections']: raise Refuse(NM + '.UnknownConnection', f"Connection '{name_of(profile)}' is not available on this device")
    return activate(profile, d, ap)
@method(NM, 'AddAndActivateConnection', 'a{sa{sv}}oo', 'oo')
def _(path, settings, d, ap):
    if d == ETH0 or ap not in having(AP): asked('nm add ?'); raise Refuse(NM + '.UnknownDevice', 'links.py only adds Wi-Fi networks, by their access point')
    net = network(bytes(objects[ap][AP]['Ssid'])); psk = take_password(settings, net[1]); asked(f'nm add {net[0]}' + (f' psk={psk}' if net[1] != 'open' else ''))
    if net[1] == 'wpa-eap': raise Refuse(NM + '.Settings.Connection.MissingSetting', '802-1x: WPA-EAP authentication requires an 802.1x setting')
    if psk == 'bad': raise BAD
    profile = save_wifi(net[0], net[1], right=net[1] == 'open' or psk == 'right'); refresh()
    return profile, activate(profile, d, ap)
@method(NM, 'DeactivateConnection', 'o')
def _(path, a):
    if a not in having(ACTIVE): raise Refuse(NM + '.ConnectionNotActive', 'The connection was not active.')
    is_, d = objects[a][ACTIVE], next((d for d in having(DEV) if dev(d)['ActiveConnection'] == a), None)
    asked(f'nm vpn {is_["Id"]} off' if is_['Type'] in ('vpn', 'wireguard') else 'nm disconnect ' + dev(d)['Interface'])
    if d: drop(d, 39)
    else: finish(a, 2); refresh()
@method(DEV, 'Disconnect')
def _(d):
    asked('nm disconnect ' + dev(d)['Interface'])
    if dev(d)['ActiveConnection'] == '/': raise Refuse(NM + '.Device.NotActive', 'This device is not active')
    drop(d, 39)
@method(WIFI, 'GetAccessPoints', '', 'ao')
def _(d): return having(AP)
@method(WIFI, 'GetAllAccessPoints', '', 'ao')
def _(d): return having(AP)
@method(WIFI, 'RequestScan', 'a{sv}')
def _(d, options):
    asked('nm scan by nmcli' if asker_is('nmcli') else 'nm scan')      # the island scans by itself every ten seconds; its button uses nmcli
    if dev(d)['State'] < 30: raise Refuse(NM + '.Device.NotAllowed', 'Scanning not allowed while unavailable')
    def done():
        for a in having(AP):                      # a little up or down, but within the same quarter, so that a widget's bars do not change
            base = next(n[2] for n in NETWORKS if n[3] == objects[a][AP]['Frequency'] and n[0].encode() == bytes(objects[a][AP]['Ssid'])); now = base + random.choice((-2, -1, 0, 0, 1, 2))
            if now // 25 == base // 25: change(a, AP, Strength=now)
        change(d, WIFI, LastScan=int(time.clock_gettime(time.CLOCK_BOOTTIME) * 1000))
    later(0.3, done)
@method(NM + '.Settings', 'ListConnections', '', 'ao')
def _(path): return list(saved)
@method(NM + '.Settings', 'GetConnectionByUuid', 's', 'o')
def _(path, wanted):
    for p in saved:
        if saved[p]['connection']['uuid'] == wanted: return p
    raise Refuse(NM + '.Settings.InvalidConnection', 'No connection with the UUID was found.')
@method(SAVED, 'GetSettings', '', 'a{sa{sv}}')
def _(profile): return saved[profile]
@method(SAVED, 'Update', 'a{sa{sv}}')
def _(profile, settings):
    psk = take_password(settings, saved[profile].get('802-11-wireless-security', {}).get('key-mgmt')); asked(f'nm update {name_of(profile)}' + (f' psk={psk}' if psk != 'none' else ''))
    if psk == 'bad': raise BAD
    saved[profile] = settings; secrets[profile] = secrets[profile] if psk == 'none' else psk == 'right'
    tell(profile, SAVED, 'Updated'); refresh()
@method(SAVED, 'Delete')
def _(profile):
    asked('nm forget ' + name_of(profile))
    used = [d for d in having(DEV) if dev(d)['ActiveConnection'] != '/' and objects[dev(d)['ActiveConnection']][ACTIVE]['Connection'] == profile]
    others = [a for a in having(VPN) if objects[a][ACTIVE]['Connection'] == profile]
    forget(profile)
    for d in used: drop(d, 38); later(0.5, autoconnect)
    for a in others: finish(a, 11); refresh()
@method(NM + '.AgentManager', 'Register', 's')             # nmcli registers to ask for passwords; nothing here uses that
def _(path, name): pass
@method(NM + '.AgentManager', 'RegisterWithCapabilities', 'su')
def _(path, name, can): pass
@method(NM + '.AgentManager', 'Unregister')
def _(path): pass
@writable(NM, 'ConnectivityCheckEnabled')
@writable(DEV, 'Autoconnect')
def _(path, name, on): asked(f'nm {name.lower()} ' + ('on' if on else 'off')); change(path, DEV if DEV in objects[path] else NM, **{name: bool(on)})
@writable(NM, 'WirelessEnabled')
def _(path, name, on):
    asked('nm wifi ' + ('on' if on else 'off')); change(NMP, NM, WirelessEnabled=bool(on))
    if not WLAN0: return
    if on: later(float(os.environ.get('LINKS_AIR') or 0.4), wifi_on)      # LINKS_AIR: how long the scanner takes
    else:
        drop(WLAN0, 0, 20); change(WLAN0, DEV, InterfaceFlags=0)
        for a in having(AP): tell(WLAN0, WIFI, 'AccessPointRemoved', 'o', a); remove(a)
        refresh()
def wifi_on():
    if not objects[NMP][NM]['WirelessEnabled'] or having(AP): return
    change(WLAN0, DEV, InterfaceFlags=3); device_state(WLAN0, 30, 42)
    for n, (ssid, security, strength, mhz, rate, *_) in enumerate(NETWORKS):
        a = add(new_path('AccessPoint'), {AP: dict(Flags=int(security != 'open'), RsnFlags={'open': 0, 'wpa-psk': 0x188, 'sae': 0x488, 'wpa-eap': 0x288}[security], Ssid=list(ssid.encode()), Frequency=mhz,
            HwAddress=f'7C:FF:4D:20:11:{n:02X}', Mode=2, MaxBitrate=rate, Bandwidth=80 if mhz > 5000 else 20, Strength=strength, LastSeen=int(time.clock_gettime(time.CLOCK_BOOTTIME)))})
        tell(WLAN0, WIFI, 'AccessPointAdded', 'o', a)
    change(WLAN0, WIFI, LastScan=int(time.clock_gettime(time.CLOCK_BOOTTIME) * 1000)); refresh(); later(0.3, autoconnect)

def network_manager():
    global ETH0, WLAN0
    add(NMP, {NM: dict(NetworkingEnabled=True, WirelessEnabled=WORLD != 'empty', WirelessHardwareEnabled=True, WwanEnabled=True, WwanHardwareEnabled=True, Version='1.58.1',
        VersionInfo=[1 << 16 | 58 << 8 | 1], ConnectivityCheckAvailable=True, ConnectivityCheckEnabled=True, State=20)})
    add(SETTINGS, {NM + '.Settings': dict(Hostname='island', CanModify=True)}); add(NMP + '/AgentManager', {NM + '.AgentManager': {}})
    always_on('lo', 32, {DEV + '.Loopback': {}}, 'loopback', '127.0.0.1', 8)
    cable = WORLD == 'wired'; mac = '3C:7C:3F:10:20:30'
    ETH0 = add_device('eth0', 1, {WIRED: dict(HwAddress=mac, PermHwAddress=mac, Speed=1000 if cable else 0, Carrier=cable)}, 30 if cable else 20, 0x10003 if cable else 1, mac, Driver='r8169')
    wired = save('Wired connection 1', '802-3-ethernet', {'802-3-ethernet': {}}, used=9 * 86400)
    if cable: refresh(); activate(wired, ETH0); arrive(ETH0, dev(ETH0)['ActiveConnection']); return
    mac = 'A4:C3:F0:10:20:31'
    WLAN0 = add_device('wlan0', 2, {WIFI: dict(HwAddress=mac, PermHwAddress=mac, Mode=2, WirelessCapabilities=1919)}, 20, 0, mac, Driver='iwlwifi')
    for n, (ssid, security) in enumerate(dict([(n[0], n[1]) for n in NETWORKS if n[6]] + FAR).items()): 
        profile = save_wifi(ssid, security, used=60 + n * 20 * 86400)
        if HARD and ssid == 'Harbour': saved[profile]['connection']['id'] = 'My house'
    if WORLD == 'empty': refresh(); return
    save('Work', 'vpn', {'vpn': {'service-type': NM + '.openvpn', 'data': dbus.Dictionary({'remote': 'vpn.example.org'}, signature='ss')}}, used=3 * 86400)
    save('Home tunnel', 'wireguard', {'wireguard': {'listen-port': dbus.UInt32(51820)}, 'ipv4': {'method': 'manual'}}, used=8 * 86400)
    next(c for c in saved.values() if c['connection']['id'] == 'Home tunnel')['connection']['interface-name'] = 'wg0'
    wifi_on(); autoconnect(); arrive(WLAN0, dev(WLAN0)['ActiveConnection'])     # connected from the start, without the delay
    change(WLAN0, WIFI, LastScan=objects[WLAN0][WIFI]['LastScan'] - 40000)      # Quickshell asks for a new one only when the last is 10 s old


# --- BlueZ.
calling = {}                                      # device -> the caller waiting for its connection
pairing = {}                                      # device -> the caller waiting for the pairing
def bt(path): return objects[path][DEVICE]
def about(path): return next(d for d in BLUETOOTH if path.endswith(d[2].replace(':', '_')))
def no(error, words): return Refuse('org.bluez.Error.' + error, words)
def add_bluetooth(entry):
    name, icon, address, paired, *_ = entry; path = f'{HCI}/dev_{address.replace(":", "_")}'
    if path not in objects:
        add(path, {DEVICE: dict(Address=address, AddressType='public' if name else 'random', Name=name, Alias=name or address.replace(':', '-'), Icon=icon, Paired=paired, Bonded=paired, Trusted=paired, Adapter=HCI,
            WakeAllowed=paired and icon.startswith('input'), RSSI=None if paired else -58)})
    return path
def connected(path, on):
    battery = about(path)[5]; change(path, DEVICE, Connected=on, ServicesResolved=on)
    if on and battery and POWER not in objects[path]: add(path, {POWER: dict(Percentage=battery, Source='HFP')})
    if not on and POWER in objects[path]: remove(path, POWER)
# As in BlueZ: a pairing needs an agent, a program that answers for the person. It goes when it says so, or leaves the bus.
agents, watches = {}, {}                          # bus name -> path of its agent
def leaves(who):
    if agents.pop(who, None): asked('bluez agent gone')
@method(AGENTS, 'RegisterAgent', 'os')
def _(path, agent, can):
    who = asker; asked(f'bluez agent {can}')
    if who in agents: raise no('AlreadyExists', 'Already Exists')
    agents[who] = agent
    if who not in watches: watches[who] = bus.watch_name_owner(who, lambda owner: owner or leaves(who))
@method(AGENTS, 'UnregisterAgent', 'o')
def _(path, agent):
    if asker not in agents: raise no('DoesNotExist', 'Does Not Exist')
    leaves(asker)
@method(AGENTS, 'RequestDefaultAgent', 'o')
def _(path, agent): pass
def ask_agent(name, sig, *args, yes=lambda *a: None, no=lambda e: None):
    who, path = next(iter(agents.items())); bus.call_async(who, path, AGENT, name, sig, args, yes, no, timeout=60)
def ready():
    if not objects[HCI][ADAPTER]['Powered']: raise no('NotReady', 'Resource Not Ready')
def forget_bluetooth(path):
    if path in pairing: pairing.pop(path)(error=no('AuthenticationCanceled', 'Authentication Canceled'))
    remove(path)

@method(ADAPTER, 'StartDiscovery')
def _(path):
    asked('bluez discover on'); ready()
    if objects[HCI][ADAPTER]['Discovering']: raise no('InProgress', 'Operation already in progress')
    change(HCI, ADAPTER, Discovering=True)
    for n, entry in enumerate(BLUETOOTH[4:]): later(0.6 + n * 0.12, lambda entry=entry: objects[HCI][ADAPTER]['Discovering'] and add_bluetooth(entry))
@method(ADAPTER, 'StopDiscovery')
def _(path):
    asked('bluez discover off'); ready()
    if not objects[HCI][ADAPTER]['Discovering']: raise no('Failed', 'No discovery started')
    stop_discovery()
def stop_discovery():
    def clear():
        if not objects[HCI][ADAPTER]['Discovering']: [forget_bluetooth(p) for p in having(DEVICE) if not bt(p)['Paired'] and p not in pairing]
    change(HCI, ADAPTER, Discovering=False); later(1, clear)
@method(ADAPTER, 'RemoveDevice', 'o')
def _(path, d):
    if d not in objects: raise no('DoesNotExist', 'Does Not Exist')
    asked('bluez forget ' + bt(d)['Alias']); ready(); connected(d, False); forget_bluetooth(d)
@method(DEVICE, 'Pair', slow=True)
def _(path, answer):
    asked('bluez pair ' + bt(path)['Alias']); ready()
    if bt(path)['Paired']: raise no('AlreadyExists', 'Already Exists')
    if path in pairing: raise no('InProgress', 'In Progress')
    pairing[path] = answer; name = about(path)[0]
    # Connected first, and only then paired or not.
    later(0.2, lambda: pairing.get(path) is answer and connected(path, True))
    if name == WANTS_CODE and agents: later(0.4, lambda: path in pairing and ask_agent('RequestPinCode', 'o', path)); return
    if name == NEVER_ENDS and agents: return
    if name == HOSTILE and agents:
        ask_agent('RequestAuthorization', 'o', f'{HCI}/dev_66_66_66_66_66_66', yes=lambda *a: asked('bluez agent let a stranger in'))
    def done():
        if pairing.get(path) is not answer: return
        if name == VANISHES: forget_bluetooth(path); return
        del pairing[path]
        if name == REFUSES or not agents: connected(path, False); answer(error=no('AuthenticationFailed', 'Authentication Failed'))
        else: change(path, DEVICE, Paired=True, Bonded=True); answer()
        if name == LETS_GO: later(1, lambda: path in objects and (connected(path, False), change(path, DEVICE, Paired=False, Bonded=False)))
        if not objects[HCI][ADAPTER]['Discovering']: stop_discovery()
    later(0.6, done)
@method(DEVICE, 'CancelPairing')
def _(path):
    asked('bluez cancel ' + bt(path)['Alias'])
    if path not in pairing: raise no('DoesNotExist', 'Does Not Exist')
    pairing.pop(path)(error=no('AuthenticationCanceled', 'Authentication Canceled')); connected(path, False)
    if agents: ask_agent('Cancel', '')
@method(DEVICE, 'Connect', slow=True)
def _(path, answer):
    asked('bluez connect ' + bt(path)['Alias']); ready()
    if bt(path)['Connected']: raise no('AlreadyConnected', 'Already Connected')
    calling[path] = answer
    def done():
        if calling.get(path) is not answer: return
        del calling[path]
        if path not in objects or not objects[HCI][ADAPTER]['Powered']: answer(error=no('Failed', 'br-connection-canceled'))
        elif about(path)[0] == OUT_OF_REACH: answer(error=no('Failed', 'br-connection-page-timeout'))
        elif not bt(path)['Paired']: answer(error=no('Failed', 'br-connection-key-missing'))
        else: connected(path, True); answer()
    later(0.5, done)
@method(DEVICE, 'Disconnect', slow=True)
def _(path, answer):
    asked('bluez disconnect ' + bt(path)['Alias']); ready()
    # Cancels a connection still in progress, as BlueZ does.
    if path in calling: calling.pop(path)(error=no('Failed', 'br-connection-canceled')); return answer()
    if not bt(path)['Connected']: raise no('NotConnected', 'Not Connected')
    later(0.5, lambda: (path in objects and connected(path, False), answer()))
@writable(DEVICE, 'Trusted', 'Blocked', 'WakeAllowed')
def _(path, name, on):
    asked(f'bluez {name.lower()} {bt(path)["Alias"]} ' + ('on' if on else 'off')); change(path, DEVICE, **{name: bool(on)})
    if name == 'Blocked' and on: connected(path, False)
@writable(DEVICE, 'Alias')
@writable(ADAPTER, 'Alias', 'Discoverable', 'DiscoverableTimeout', 'Pairable', 'PairableTimeout')
def _(path, name, value): asked(f'bluez {name.lower()} {value}'); change(path, DEVICE if DEVICE in objects[path] else ADAPTER, **{name: value})
@writable(ADAPTER, 'Powered')
def _(path, name, on):
    asked('bluez power ' + ('on' if on else 'off')); a = objects[HCI][ADAPTER]
    if a['Powered'] == on: return
    change(HCI, ADAPTER, PowerState='off-enabling' if on else 'on-disabling')
    def done():
        if not on:
            for p in having(DEVICE): connected(p, False)
            if a['Discovering']: stop_discovery()
        change(HCI, ADAPTER, Powered=bool(on), PowerState='on' if on else 'off')
    later(0.3, done)

def bluez():
    if WORLD == 'wired': return
    on = WORLD == 'full'
    add('/org/bluez', {AGENTS: {}})
    add(HCI, {ADAPTER: dict(Address='A4:C3:F0:10:20:32', AddressType='public', Name='island', Alias='island', Powered=on, PowerState='on' if on else 'off', Pairable=True, DiscoverableTimeout=180, Roles=['central', 'peripheral'])})
    for entry in BLUETOOTH[:4]:
        path = add_bluetooth(entry)
        if on and entry[4]: connected(path, True)


# --- UPower.
def upower():
    has = WORLD == 'full'; add(UPP, {UP: dict(DaemonVersion='1.91.5', OnBattery=has, LidIsPresent=has)}); now = int(time.time())
    if has: add(UPP + '/devices/battery_BAT0', {UP + '.Device': dict(BATTERY, NativePath='BAT0', Vendor='Made up', Model='Island 51', UpdateTime=now, WarningLevel=1, BatteryLevel=1)})
    add(UPP + '/devices/DisplayDevice', {UP + '.Device': dict(BATTERY, UpdateTime=now, WarningLevel=1, BatteryLevel=1) if has else dict(IconName='battery-missing-symbolic')})
@method(UP, 'EnumerateDevices', '', 'ao')
def _(path): return [p for p in having(UP + '.Device') if not p.endswith('DisplayDevice')]
@method(UP, 'GetDisplayDevice', '', 'o')
def _(path): return UPP + '/devices/DisplayDevice'
@method(UP, 'GetCriticalAction', '', 's')
def _(path): return 'PowerOff'

random.seed(5)
network_manager(); bluez(); upower()
bus._register_object_path('/', on_message, None, True)
names = [dbus.service.BusName(n, bus) for n in (NM, UP)]
# LINKS_LATE=1: BlueZ appears only once the file DIR/bluez exists.
def late():
    if os.environ.get('LINKS_LATE') and not os.path.exists(os.path.join(DIR, 'bluez')): return True
    names.append(dbus.service.BusName('org.bluez', bus))
if late(): GLib.timeout_add(100, late)
def plug():
    change(ETH0, WIRED, Speed=1000, Carrier=True); device_state(ETH0, 30); refresh()
    activate(next(p for p, c in saved.items() if c['connection']['type'] == '802-3-ethernet'), ETH0); return True
GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR1, plug)
# DIR/battery holds "PERCENT STATE ON-BATTERY SECONDS": UPower's number for the state, 0 or 1, and how long it lasts or takes.
def drain():
    part, state, falls, left = open(os.path.join(DIR, 'battery')).read().split()
    change(UPP, UP, OnBattery=falls == '1')
    for path in (UPP + '/devices/battery_BAT0', UPP + '/devices/DisplayDevice'):
        change(path, UP + '.Device', Percentage=float(part), State=int(state), TimeToEmpty=int(left) if state == '2' else 0, TimeToFull=int(left) if state == '1' else 0)
    return True
GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR2, drain)
open(os.path.join(DIR, 'ready'), 'w').close()
GLib.MainLoop().run()
