import { serialDmxDeviceInstance } from "./serialDmxDeviceInstance";
import type { SerialDmxMachineBindingIdentity, SerialPortSummary } from "./types";

const hasNonemptyUsbIdentityText = (value: string | null | undefined) =>
  typeof value === "string" && value.trim().length > 0;

/**
 * This UI eligibility is deliberately as strict as the native machine-local
 * binding boundary. A visible COM/PnP row with a missing or zero VID/PID is
 * diagnostic data only: it must never become a Confirm candidate.
 */
export const hasExactMachineLocalOpenDmxIdentity = (
  port: SerialPortSummary | undefined,
): port is SerialPortSummary => Boolean(
  port
  && hasNonemptyUsbIdentityText(port.name)
  && hasNonemptyUsbIdentityText(port.port_type)
  && typeof port.usb_vid === "number"
  && Number.isInteger(port.usb_vid)
  && port.usb_vid > 0
  && port.usb_vid <= 0xffff
  && typeof port.usb_pid === "number"
  && Number.isInteger(port.usb_pid)
  && port.usb_pid > 0
  && port.usb_pid <= 0xffff
  && hasNonemptyUsbIdentityText(port.serial_number)
  && hasNonemptyUsbIdentityText(port.manufacturer)
  && hasNonemptyUsbIdentityText(port.product)
  && Boolean(serialDmxDeviceInstance(port)),
);

/**
 * A serial Windows never got from the device: a cable without a USB serial
 * descriptor gets a location instance such as `6&1824F623&0&2`, reported only
 * as its first fragment (`6`). Mirrors the native `serial_is_location_fragment`.
 */
const serialIsLocationFragment = (
  serial: string | null | undefined,
  windowsInstance: string | null | undefined,
): boolean => {
  if (!serial || !windowsInstance) return false;
  const prefix = `${serial}&`;
  return windowsInstance.split(/[\\+]/).some(segment => segment.length > prefix.length && segment.startsWith(prefix));
};

/**
 * The same physical cable, by any stable identity. Mirrors the native rule:
 * COM name, platform instance, or VID+PID+serial (a cloned serial counts as
 * the same cable so a port swap can never swap universes). A location
 * fragment is no serial, so two serial-less cables stay two cables.
 */
export const sameUsbDmxCable = (
  identity: SerialDmxMachineBindingIdentity,
  port: SerialPortSummary,
): boolean => {
  const sameText = (left: string | null | undefined, right: string | null | undefined) =>
    Boolean(left && right && left.toLowerCase() === right.toLowerCase());
  const deviceSerials = !serialIsLocationFragment(identity.serial_number, identity.windows_device_instance_id)
    && !serialIsLocationFragment(port.serial_number, port.windows_device_instance_id);
  return sameText(identity.port_name, port.name)
    || sameText(identity.windows_device_instance_id, port.windows_device_instance_id)
    || sameText(identity.macos_device_instance_id, port.macos_device_instance_id)
    || (deviceSerials
      && identity.usb_vid === port.usb_vid
      && identity.usb_pid === port.usb_pid
      && identity.serial_number === port.serial_number);
};
