import CoreHID
import Foundation

// USB boot keyboard and five-button relative mouse. Mouse reports contain
// a button mask, signed little-endian X/Y, wheel and horizontal pan.
enum Input {
    case keyboard, mouse

    var descriptor: Data {
        switch self {
        case .keyboard:
            return Data([
                0x05,1, 0x09,6, 0xa1,1, 0x05,7, 0x19,0xe0, 0x29,0xe7,
                0x15,0, 0x25,1, 0x75,1, 0x95,8, 0x81,2,
                0x75,8, 0x95,1, 0x81,1, 0x19,0, 0x29,0xdf,
                0x15,0, 0x26,0xdf,0, 0x75,8, 0x95,6, 0x81,0, 0xc0
            ])
        case .mouse:
            return Data([
                0x05,1, 0x09,2, 0xa1,1, 0x09,1, 0xa1,0,
                0x05,9, 0x19,1, 0x29,5, 0x15,0, 0x25,1,
                0x95,5, 0x75,1, 0x81,2, 0x95,1, 0x75,3, 0x81,1,
                0x05,1, 0x09,0x30, 0x09,0x31, 0x16,1,0x80, 0x26,0xff,0x7f,
                0x75,16, 0x95,2, 0x81,6,
                0x09,0x38, 0x15,0x81, 0x25,0x7f, 0x75,8, 0x95,1, 0x81,6,
                0x05,0x0c, 0x0a,0x38,0x02, 0x81,6, 0xc0, 0xc0
            ])
        }
    }
}

final class Receiver: HIDVirtualDeviceDelegate, Sendable {
    func hidVirtualDevice(_ device: HIDVirtualDevice, receivedSetReportRequestOfType type: HIDReportType,
                          id: HIDReportID?, data: Data) async throws {}
    func hidVirtualDevice(_ device: HIDVirtualDevice, receivedGetReportRequestOfType type: HIDReportType,
                          id: HIDReportID?, maxSize: Int) async throws -> Data { Data() }
}

@main struct Program {
    static func main() async throws {
        let input: Input
        switch Array(CommandLine.arguments.dropFirst()) {
        case ["--hid-keyboard-stdin"]: input = .keyboard
        case ["--hid-mouse-stdin"]: input = .mouse
        default: exit(64)
        }
        let keyboard = input == .keyboard
        let size = keyboard ? 8 : 7
        let properties = HIDVirtualDevice.Properties(
            descriptor: input.descriptor, vendorID: keyboard ? 0x05ac : 0x1209,
            productID: keyboard ? 0x024f : 0x0001, transport: .virtual,
            product: keyboard ? "Lan Mouse Keyboard" : "Lan Mouse Pointer",
            manufacturer: "Lan Mouse", uniqueID: "lan-mouse.\(ProcessInfo.processInfo.processIdentifier)")
        guard let device = HIDVirtualDevice(properties: properties) else { exit(69) }
        let receiver = Receiver()
        await device.activate(delegate: receiver)
        let neutral = Data(repeating: 0, count: size)
        try await device.dispatchInputReport(data: neutral, timestamp: .now)
        if !keyboard { try FileHandle.standardOutput.write(contentsOf: Data([1])) }
        var report = Data()
        do {
            while let bytes = try FileHandle.standardInput.read(upToCount: size - report.count), !bytes.isEmpty {
                report.append(bytes)
                if report.count == size {
                    try await device.dispatchInputReport(data: report, timestamp: .now)
                    report.removeAll(keepingCapacity: true)
                }
            }
            guard report.isEmpty else { throw CocoaError(.fileReadCorruptFile) }
        } catch {
            try? await device.dispatchInputReport(data: neutral, timestamp: .now)
            throw error
        }
        try await device.dispatchInputReport(data: neutral, timestamp: .now)
        withExtendedLifetime(receiver) {}
    }
}
