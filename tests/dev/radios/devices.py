"""The Bluetooth of demo-radios: one adapter for this machine and three devices near it.

The adapter is attached to the kernel's /dev/vhci, where BlueZ finds it like any other. The
devices are complete Bluetooth stacks (Bumble, github.com/google/bumble) that reach it
over a simulated radio: they advertise, pair, keep keys and answer by themselves.
Bluetooth Low Energy only, as Bumble's controller has no classic part.

    devices.py ADDRESS          runs until it is stopped; says "ready" when all are up
"""
import asyncio
import logging
import sys

from bumble import data_types, gatt, hci, pairing
from bumble.controller import Controller
from bumble.core import AdvertisingData, Appearance
from bumble.device import Device
from bumble.hci import Address
from bumble.host import Host
from bumble.link import LocalLink
from bumble.profiles.battery_service import BatteryService
from bumble.profiles.device_information_service import DeviceInformationService
from bumble.transport import open_transport

Kind = Appearance.Category
READ = gatt.Characteristic.Properties.READ
# A mouse with three buttons and a wheel. It never moves by itself.
MOUSE = bytes.fromhex(
    "05010902a10185010901a100050919012903150025019503750181029501750581"
    "0305010930093109381581257f750895038106c0c0"
)


def mouse():
    """The human interface service: from it the kernel makes a pointer device."""

    def one(uuid, value, properties=READ, permissions=gatt.Characteristic.READ_REQUIRES_ENCRYPTION, more=()):
        return gatt.Characteristic(uuid, properties, permissions, value, list(more))

    kind = gatt.Descriptor(gatt.GATT_REPORT_REFERENCE_DESCRIPTOR, gatt.Descriptor.READABLE, bytes([1, 1]))
    return gatt.Service(
        gatt.GATT_HUMAN_INTERFACE_DEVICE_SERVICE,
        [
            one(gatt.GATT_HID_INFORMATION_CHARACTERISTIC, bytes([0x11, 1, 0, 2])),
            one(gatt.GATT_REPORT_MAP_CHARACTERISTIC, MOUSE),
            one(gatt.GATT_REPORT_CHARACTERISTIC, bytes(4), READ | gatt.Characteristic.Properties.NOTIFY, more=[kind]),
            one(
                gatt.GATT_HID_CONTROL_POINT_CHARACTERISTIC,
                gatt.CharacteristicValue(write=lambda _connection, _value: None),
                gatt.Characteristic.Properties.WRITE_WITHOUT_RESPONSE,
                gatt.Characteristic.WRITEABLE,
            ),
        ],
    )


# name, address, what it is, battery in percent or None, what else it can do
DEVICES = [
    ("Cicada Headphones", "D2:13:5A:00:00:01", (Kind.WEARABLE_AUDIO_DEVICE, Appearance.WearableAudioDeviceSubcategory.HEADPHONES), 72, []),
    ("Pebble Mouse", "D2:13:5A:00:00:02", (Kind.HUMAN_INTERFACE_DEVICE, Appearance.HumanInterfaceDeviceSubcategory.MOUSE), 14, [mouse]),
    ("Moss Phone", "D2:13:5A:00:00:03", (Kind.PHONE, Appearance.PhoneSubcategory.GENERIC_PHONE), None, []),
]


class Adapter(Controller):
    """The adapter that BlueZ uses. Bumble's own controller ignores the cancelling of a connection
    and then refuses all others, so this cancels one when a device does not answer."""

    def on_hci_le_create_connection_cancel_command(self, _command):
        if self.pending_le_connection is None:
            return hci.HCI_StatusReturnParameters(hci.HCI_ErrorCode.COMMAND_DISALLOWED_ERROR)
        peer, self.pending_le_connection = self.pending_le_connection.peer_address, None
        asyncio.get_running_loop().call_soon(self.took_back, peer)
        return hci.HCI_StatusReturnParameters(hci.HCI_ErrorCode.SUCCESS)

    def took_back(self, peer):
        said = dict(
            status=hci.HCI_ErrorCode.UNKNOWN_CONNECTION_IDENTIFIER_ERROR, connection_handle=0, role=hci.Role.CENTRAL,
            peer_address_type=peer.address_type, peer_address=peer,
            connection_interval=0, peripheral_latency=0, supervision_timeout=0, central_clock_accuracy=0,
        )
        if self.le_event_mask & (1 << (hci.HCI_LE_ENHANCED_CONNECTION_COMPLETE_EVENT - 1)):
            none = hci.Address.ANY_RANDOM
            self.send_hci_packet(hci.HCI_LE_Enhanced_Connection_Complete_Event(
                local_resolvable_private_address=none, peer_resolvable_private_address=none, **said))
        else:
            self.send_hci_packet(hci.HCI_LE_Connection_Complete_Event(**said))


async def near(link, name, address, kind, battery, more):
    host = Host()
    host.controller = Controller(name, host_source=host, link=link)
    device = Device(name=name, address=Address(address), host=host)
    device.pairing_config_factory = lambda _connection: pairing.PairingConfig(
        sc=True, mitm=False, bonding=True,
        delegate=pairing.PairingDelegate(pairing.PairingDelegate.IoCapability.NO_OUTPUT_NO_INPUT),
    )
    services = [DeviceInformationService(manufacturer_name="demo-radios", model_number=name)]
    if battery is not None:
        services.append(BatteryService(lambda _connection: battery))
    services += [make() for make in more]
    device.add_services(services)
    device.advertising_data = bytes(AdvertisingData([
        data_types.Flags(AdvertisingData.Flags.LE_GENERAL_DISCOVERABLE_MODE | AdvertisingData.Flags.BR_EDR_NOT_SUPPORTED),
        data_types.Appearance(*kind),
        data_types.CompleteLocalName(name),
    ]))
    await device.power_on()
    await device.start_advertising(auto_restart=True)
    return device


async def main(address):
    link = LocalLink()
    async with await open_transport("vhci") as here:
        Adapter("this machine", host_source=here.source, host_sink=here.sink, link=link, public_address=address)
        there = [await near(link, *each) for each in DEVICES]
        print("ready:", ", ".join(d.name for d in there), flush=True)
        await here.source.terminated


logging.basicConfig(level=logging.WARNING)
asyncio.run(main(sys.argv[1]))
