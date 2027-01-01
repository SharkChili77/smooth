#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

pub mod core {
    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct GUID {
        pub data1: u32,
        pub data2: u16,
        pub data3: u16,
        pub data4: [u8; 8],
    }

    impl GUID {
        pub const fn from_u128(uuid: u128) -> Self {
            Self {
                data1: (uuid >> 96) as u32,
                data2: ((uuid >> 80) & 0xffff) as u16,
                data3: ((uuid >> 64) & 0xffff) as u16,
                data4: (uuid as u64).to_be_bytes(),
            }
        }
    }
}

pub mod Win32 {
    pub mod Foundation {
        use std::ffi::c_void;

        pub type HANDLE = *mut c_void;
        pub type HMODULE = *mut c_void;
        pub type HWND = *mut c_void;
        pub type BOOL = i32;
        pub type NTSTATUS = i32;
        pub type HRESULT = i32;
        pub const S_OK: HRESULT = 0;
        pub const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
        pub const FALSE: BOOL = 0;
        pub const TRUE: BOOL = 1;
        pub const GENERIC_READ: u32 = 0x8000_0000;
        pub const GENERIC_WRITE: u32 = 0x4000_0000;
        pub const ERROR_SUCCESS: u32 = 0;
        pub const ERROR_IO_PENDING: u32 = 997;
        pub const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
        pub const WAIT_OBJECT_0: u32 = 0;
        pub const WAIT_TIMEOUT: u32 = 258;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            pub fn CloseHandle(hObject: HANDLE) -> BOOL;
            pub fn GetLastError() -> u32;
        }
    }

    pub mod Storage {
        pub mod FileSystem {
            use super::super::Foundation::{BOOL, HANDLE};
            use super::super::System::IO::OVERLAPPED;
            use std::ffi::c_void;

            pub const FILE_SHARE_READ: u32 = 1;
            pub const FILE_SHARE_WRITE: u32 = 2;
            pub const OPEN_EXISTING: u32 = 3;
            pub const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;

            #[link(name = "kernel32")]
            unsafe extern "system" {
                pub fn CreateFileW(
                    lpFileName: *const u16,
                    dwDesiredAccess: u32,
                    dwShareMode: u32,
                    lpSecurityAttributes: *const c_void,
                    dwCreationDisposition: u32,
                    dwFlagsAndAttributes: u32,
                    hTemplateFile: HANDLE,
                ) -> HANDLE;
                pub fn ReadFile(
                    hFile: HANDLE,
                    lpBuffer: *mut u8,
                    nNumberOfBytesToRead: u32,
                    lpNumberOfBytesRead: *mut u32,
                    lpOverlapped: *mut OVERLAPPED,
                ) -> BOOL;
                pub fn WriteFile(
                    hFile: HANDLE,
                    lpBuffer: *const u8,
                    nNumberOfBytesToWrite: u32,
                    lpNumberOfBytesWritten: *mut u32,
                    lpOverlapped: *mut OVERLAPPED,
                ) -> BOOL;
            }
        }
    }

    pub mod System {
        pub mod IO {
            use super::super::Foundation::{BOOL, HANDLE};
            use std::ffi::c_void;

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub union OVERLAPPED_0 {
                pub Anonymous: OVERLAPPED_0_0,
                pub Pointer: *mut c_void,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct OVERLAPPED_0_0 {
                pub Offset: u32,
                pub OffsetHigh: u32,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct OVERLAPPED {
                pub Internal: usize,
                pub InternalHigh: usize,
                pub Anonymous: OVERLAPPED_0,
                pub hEvent: HANDLE,
            }

            #[link(name = "kernel32")]
            unsafe extern "system" {
                pub fn CancelIoEx(hFile: HANDLE, lpOverlapped: *const OVERLAPPED) -> BOOL;
                pub fn GetOverlappedResult(
                    hFile: HANDLE,
                    lpOverlapped: *const OVERLAPPED,
                    lpNumberOfBytesTransferred: *mut u32,
                    bWait: BOOL,
                ) -> BOOL;
                pub fn DeviceIoControl(
                    hDevice: HANDLE,
                    dwIoControlCode: u32,
                    lpInBuffer: *const c_void,
                    nInBufferSize: u32,
                    lpOutBuffer: *mut c_void,
                    nOutBufferSize: u32,
                    lpBytesReturned: *mut u32,
                    lpOverlapped: *mut OVERLAPPED,
                ) -> BOOL;
            }
        }

        pub mod Threading {
            use super::super::Foundation::HANDLE;
            use std::ffi::c_void;

            #[link(name = "kernel32")]
            unsafe extern "system" {
                pub fn CreateEventW(
                    lpEventAttributes: *const c_void,
                    bManualReset: i32,
                    bInitialState: i32,
                    lpName: *const u16,
                ) -> HANDLE;
                pub fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: u32) -> u32;
            }
        }

        pub mod LibraryLoader {
            use super::super::Foundation::HMODULE;

            pub type FARPROC = Option<unsafe extern "system" fn() -> isize>;

            #[link(name = "kernel32")]
            unsafe extern "system" {
                pub fn LoadLibraryW(lpLibFileName: *const u16) -> HMODULE;
                pub fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> FARPROC;
            }
        }
    }

    pub mod Devices {
        pub mod Properties {
            use crate::windows_sys::core::GUID;

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct DEVPROPKEY {
                pub fmtid: GUID,
                pub pid: u32,
            }

            pub const DEVPKEY_Device_ContainerId: DEVPROPKEY = DEVPROPKEY {
                fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c),
                pid: 2,
            };
            pub const DEVPKEY_Device_DeviceDesc: DEVPROPKEY = DEVPROPKEY {
                fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
                pid: 2,
            };
            pub const DEVPKEY_Device_Class: DEVPROPKEY = DEVPROPKEY {
                fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
                pid: 9,
            };
            pub const DEVPKEY_Device_FriendlyName: DEVPROPKEY = DEVPROPKEY {
                fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
                pid: 14,
            };
            pub const DEVPKEY_NAME: DEVPROPKEY = DEVPROPKEY {
                fmtid: GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac),
                pid: 10,
            };
        }

        pub mod DeviceAndDriverInstallation {
            use super::super::Foundation::BOOL;
            use super::Properties::DEVPROPKEY;
            use crate::windows_sys::core::GUID;
            use std::ffi::c_void;

            pub type HDEVINFO = isize;
            pub const DIGCF_PRESENT: u32 = 2;
            pub const DIGCF_DEVICEINTERFACE: u32 = 16;
            pub const DIGCF_ALLCLASSES: u32 = 4;

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct SP_DEVINFO_DATA {
                pub cbSize: u32,
                pub ClassGuid: GUID,
                pub DevInst: u32,
                pub Reserved: usize,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct SP_DEVICE_INTERFACE_DATA {
                pub cbSize: u32,
                pub InterfaceClassGuid: GUID,
                pub Flags: u32,
                pub Reserved: usize,
            }

            #[repr(C)]
            pub struct SP_DEVICE_INTERFACE_DETAIL_DATA_W {
                pub cbSize: u32,
                pub DevicePath: [u16; 1],
            }

            #[link(name = "setupapi")]
            unsafe extern "system" {
                pub fn SetupDiGetClassDevsW(
                    ClassGuid: *const GUID,
                    Enumerator: *const u16,
                    hwndParent: *mut c_void,
                    Flags: u32,
                ) -> HDEVINFO;
                pub fn SetupDiEnumDeviceInfo(
                    DeviceInfoSet: HDEVINFO,
                    MemberIndex: u32,
                    DeviceInfoData: *mut SP_DEVINFO_DATA,
                ) -> BOOL;
                pub fn SetupDiEnumDeviceInterfaces(
                    DeviceInfoSet: HDEVINFO,
                    DeviceInfoData: *const SP_DEVINFO_DATA,
                    InterfaceClassGuid: *const GUID,
                    MemberIndex: u32,
                    DeviceInterfaceData: *mut SP_DEVICE_INTERFACE_DATA,
                ) -> BOOL;
                pub fn SetupDiGetDeviceInterfaceDetailW(
                    DeviceInfoSet: HDEVINFO,
                    DeviceInterfaceData: *const SP_DEVICE_INTERFACE_DATA,
                    DeviceInterfaceDetailData: *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W,
                    DeviceInterfaceDetailDataSize: u32,
                    RequiredSize: *mut u32,
                    DeviceInfoData: *mut SP_DEVINFO_DATA,
                ) -> BOOL;
                pub fn SetupDiGetDeviceInstanceIdW(
                    DeviceInfoSet: HDEVINFO,
                    DeviceInfoData: *const SP_DEVINFO_DATA,
                    DeviceInstanceId: *mut u16,
                    DeviceInstanceIdSize: u32,
                    RequiredSize: *mut u32,
                ) -> BOOL;
                pub fn SetupDiGetDevicePropertyW(
                    DeviceInfoSet: HDEVINFO,
                    DeviceInfoData: *const SP_DEVINFO_DATA,
                    PropertyKey: *const DEVPROPKEY,
                    PropertyType: *mut u32,
                    PropertyBuffer: *mut u8,
                    PropertyBufferSize: u32,
                    RequiredSize: *mut u32,
                    Flags: u32,
                ) -> BOOL;
                pub fn SetupDiDestroyDeviceInfoList(DeviceInfoSet: HDEVINFO) -> BOOL;
            }
        }

        pub mod HumanInterfaceDevice {
            use super::super::Foundation::{BOOL, HANDLE, NTSTATUS};
            use crate::windows_sys::core::GUID;
            use std::ffi::c_void;

            pub type PHIDP_PREPARSED_DATA = isize;
            pub type HIDP_REPORT_TYPE = i32;
            pub const HidP_Input: HIDP_REPORT_TYPE = 0;
            pub const HidP_Output: HIDP_REPORT_TYPE = 1;
            pub const HidP_Feature: HIDP_REPORT_TYPE = 2;
            pub const HIDP_STATUS_SUCCESS: NTSTATUS = 0x0011_0000;

            #[repr(C)]
            #[derive(Clone, Copy, Default)]
            pub struct HIDD_ATTRIBUTES {
                pub Size: u32,
                pub VendorID: u16,
                pub ProductID: u16,
                pub VersionNumber: u16,
            }

            #[repr(C)]
            #[derive(Clone, Copy, Default)]
            pub struct HIDP_CAPS {
                pub Usage: u16,
                pub UsagePage: u16,
                pub InputReportByteLength: u16,
                pub OutputReportByteLength: u16,
                pub FeatureReportByteLength: u16,
                pub Reserved: [u16; 17],
                pub NumberLinkCollectionNodes: u16,
                pub NumberInputButtonCaps: u16,
                pub NumberInputValueCaps: u16,
                pub NumberInputDataIndices: u16,
                pub NumberOutputButtonCaps: u16,
                pub NumberOutputValueCaps: u16,
                pub NumberOutputDataIndices: u16,
                pub NumberFeatureButtonCaps: u16,
                pub NumberFeatureValueCaps: u16,
                pub NumberFeatureDataIndices: u16,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct HIDP_VALUE_CAPS_Range {
                pub UsageMin: u16,
                pub UsageMax: u16,
                pub StringMin: u16,
                pub StringMax: u16,
                pub DesignatorMin: u16,
                pub DesignatorMax: u16,
                pub DataIndexMin: u16,
                pub DataIndexMax: u16,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct HIDP_VALUE_CAPS_NotRange {
                pub Usage: u16,
                pub Reserved1: u16,
                pub StringIndex: u16,
                pub Reserved2: u16,
                pub DesignatorIndex: u16,
                pub Reserved3: u16,
                pub DataIndex: u16,
                pub Reserved4: u16,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub union HIDP_VALUE_CAPS_0 {
                pub Range: HIDP_VALUE_CAPS_Range,
                pub NotRange: HIDP_VALUE_CAPS_NotRange,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct HIDP_VALUE_CAPS {
                pub UsagePage: u16,
                pub ReportID: u8,
                pub IsAlias: u8,
                pub BitField: u16,
                pub LinkCollection: u16,
                pub LinkUsage: u16,
                pub LinkUsagePage: u16,
                pub IsRange: u8,
                pub IsStringRange: u8,
                pub IsDesignatorRange: u8,
                pub IsAbsolute: u8,
                pub HasNull: u8,
                pub Reserved: u8,
                pub BitSize: u16,
                pub ReportCount: u16,
                pub Reserved2: [u16; 5],
                pub UnitsExp: u32,
                pub Units: u32,
                pub LogicalMin: i32,
                pub LogicalMax: i32,
                pub PhysicalMin: i32,
                pub PhysicalMax: i32,
                pub Anonymous: HIDP_VALUE_CAPS_0,
            }

            #[link(name = "hid")]
            unsafe extern "system" {
                pub fn HidD_GetHidGuid(HidGuid: *mut GUID);
                pub fn HidD_GetAttributes(HidDeviceObject: HANDLE, Attributes: *mut HIDD_ATTRIBUTES) -> BOOL;
                pub fn HidD_GetProductString(HidDeviceObject: HANDLE, Buffer: *mut c_void, BufferLength: u32) -> BOOL;
                pub fn HidD_GetFeature(HidDeviceObject: HANDLE, ReportBuffer: *mut c_void, ReportBufferLength: u32) -> BOOL;
                pub fn HidD_SetFeature(HidDeviceObject: HANDLE, ReportBuffer: *const c_void, ReportBufferLength: u32) -> BOOL;
                pub fn HidD_GetInputReport(HidDeviceObject: HANDLE, ReportBuffer: *mut c_void, ReportBufferLength: u32) -> BOOL;
                pub fn HidD_FlushQueue(HidDeviceObject: HANDLE) -> BOOL;
                pub fn HidD_GetPreparsedData(HidDeviceObject: HANDLE, PreparsedData: *mut PHIDP_PREPARSED_DATA) -> BOOL;
                pub fn HidD_FreePreparsedData(PreparsedData: PHIDP_PREPARSED_DATA) -> BOOL;
                pub fn HidP_GetCaps(PreparsedData: PHIDP_PREPARSED_DATA, Capabilities: *mut HIDP_CAPS) -> NTSTATUS;
                pub fn HidP_GetSpecificValueCaps(
                    ReportType: HIDP_REPORT_TYPE,
                    UsagePage: u16,
                    LinkCollection: u16,
                    Usage: u16,
                    ValueCaps: *mut HIDP_VALUE_CAPS,
                    ValueCapsLength: *mut u16,
                    PreparsedData: PHIDP_PREPARSED_DATA,
                ) -> NTSTATUS;
                pub fn HidP_GetUsageValue(
                    ReportType: HIDP_REPORT_TYPE,
                    UsagePage: u16,
                    LinkCollection: u16,
                    Usage: u16,
                    UsageValue: *mut u32,
                    PreparsedData: PHIDP_PREPARSED_DATA,
                    Report: *const u8,
                    ReportLength: u32,
                ) -> NTSTATUS;
            }
        }

        pub mod Bluetooth {
            use super::super::Foundation::{BOOL, HANDLE, HRESULT};
            use crate::windows_sys::core::GUID;

            pub const AF_BTH: u16 = 32;
            pub const BTHPROTO_RFCOMM: i32 = 3;
            pub const BLUETOOTH_MAX_NAME_SIZE: usize = 248;
            pub const BLUETOOTH_GATT_FLAG_NONE: u32 = 0;

            #[repr(C)]
            #[derive(Clone, Copy, Default)]
            pub struct BLUETOOTH_FIND_RADIO_PARAMS {
                pub dwSize: u32,
            }

            #[repr(C)]
            #[derive(Clone, Copy, Default)]
            pub struct BLUETOOTH_ADDRESS {
                pub Anonymous: BLUETOOTH_ADDRESS_0,
            }
            #[repr(C)]
            #[derive(Clone, Copy)]
            pub union BLUETOOTH_ADDRESS_0 {
                pub ullLong: u64,
                pub rgBytes: [u8; 6],
            }
            impl Default for BLUETOOTH_ADDRESS_0 {
                fn default() -> Self {
                    Self { ullLong: 0 }
                }
            }

            #[repr(C)]
            #[derive(Clone, Copy, Default)]
            pub struct SYSTEMTIME {
                pub wYear: u16,
                pub wMonth: u16,
                pub wDayOfWeek: u16,
                pub wDay: u16,
                pub wHour: u16,
                pub wMinute: u16,
                pub wSecond: u16,
                pub wMilliseconds: u16,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct BLUETOOTH_DEVICE_INFO {
                pub dwSize: u32,
                pub Address: BLUETOOTH_ADDRESS,
                pub ulClassofDevice: u32,
                pub fConnected: BOOL,
                pub fRemembered: BOOL,
                pub fAuthenticated: BOOL,
                pub stLastSeen: SYSTEMTIME,
                pub stLastUsed: SYSTEMTIME,
                pub szName: [u16; BLUETOOTH_MAX_NAME_SIZE],
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct BLUETOOTH_DEVICE_SEARCH_PARAMS {
                pub dwSize: u32,
                pub fReturnAuthenticated: BOOL,
                pub fReturnRemembered: BOOL,
                pub fReturnUnknown: BOOL,
                pub fReturnConnected: BOOL,
                pub fIssueInquiry: BOOL,
                pub cTimeoutMultiplier: u8,
                pub hRadio: HANDLE,
            }

            #[repr(C, packed(1))]
            #[derive(Clone, Copy)]
            pub struct SOCKADDR_BTH {
                pub addressFamily: u16,
                pub btAddr: u64,
                pub serviceClassId: GUID,
                pub port: u32,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub union BTH_LE_UUID_0 {
                pub ShortUuid: u16,
                pub LongUuid: GUID,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct BTH_LE_UUID {
                pub IsShortUuid: u8,
                pub Value: BTH_LE_UUID_0,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct BTH_LE_GATT_SERVICE {
                pub ServiceUuid: BTH_LE_UUID,
                pub AttributeHandle: u16,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct BTH_LE_GATT_CHARACTERISTIC {
                pub ServiceHandle: u16,
                pub CharacteristicUuid: BTH_LE_UUID,
                pub AttributeHandle: u16,
                pub CharacteristicValueHandle: u16,
                pub IsBroadcastable: u8,
                pub IsReadable: u8,
                pub IsWritable: u8,
                pub IsWritableWithoutResponse: u8,
                pub IsSignedWritable: u8,
                pub IsNotifiable: u8,
                pub IsIndicatable: u8,
                pub HasExtendedProperties: u8,
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct BTH_LE_GATT_CHARACTERISTIC_VALUE {
                pub DataSize: u32,
                pub Data: [u8; 1],
            }

            #[link(name = "bthprops")]
            unsafe extern "system" {
                pub fn BluetoothFindFirstRadio(
                    pbtfrp: *const BLUETOOTH_FIND_RADIO_PARAMS,
                    phRadio: *mut HANDLE,
                ) -> HANDLE;
                pub fn BluetoothFindNextRadio(hFind: HANDLE, phRadio: *mut HANDLE) -> BOOL;
                pub fn BluetoothFindRadioClose(hFind: HANDLE) -> BOOL;
                pub fn BluetoothFindFirstDevice(
                    pbtsp: *const BLUETOOTH_DEVICE_SEARCH_PARAMS,
                    pbtdi: *mut BLUETOOTH_DEVICE_INFO,
                ) -> HANDLE;
                pub fn BluetoothFindNextDevice(hFind: HANDLE, pbtdi: *mut BLUETOOTH_DEVICE_INFO) -> BOOL;
                pub fn BluetoothFindDeviceClose(hFind: HANDLE) -> BOOL;
            }

            #[link(name = "bluetoothapis")]
            unsafe extern "system" {
                pub fn BluetoothGATTGetCharacteristics(
                    hDevice: HANDLE,
                    Service: *const BTH_LE_GATT_SERVICE,
                    CharacteristicsBufferCount: u16,
                    CharacteristicsBuffer: *mut BTH_LE_GATT_CHARACTERISTIC,
                    CharacteristicsBufferActual: *mut u16,
                    Flags: u32,
                ) -> HRESULT;
                pub fn BluetoothGATTGetCharacteristicValue(
                    hDevice: HANDLE,
                    Characteristic: *const BTH_LE_GATT_CHARACTERISTIC,
                    CharacteristicValueDataSize: u32,
                    CharacteristicValue: *mut BTH_LE_GATT_CHARACTERISTIC_VALUE,
                    CharacteristicValueSizeRequired: *mut u16,
                    Flags: u32,
                ) -> HRESULT;
            }
        }
    }

    pub mod Networking {
        pub mod WinSock {
            use std::ffi::c_void;

            pub type SOCKET = usize;
            pub const INVALID_SOCKET: SOCKET = !0;
            pub const SOCK_STREAM: i32 = 1;
            pub const SOL_SOCKET: i32 = 0xffff;
            pub const SO_ERROR: i32 = 0x1007;
            pub const FIONBIO: i32 = -2147195266;
            pub const WSAEWOULDBLOCK: i32 = 10035;

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct WSADATA {
                pub wVersion: u16,
                pub wHighVersion: u16,
                pub iMaxSockets: u16,
                pub iMaxUdpDg: u16,
                pub lpVendorInfo: *mut u8,
                pub szDescription: [u8; 257],
                pub szSystemStatus: [u8; 129],
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct FD_SET {
                pub fd_count: u32,
                pub fd_array: [SOCKET; 64],
            }

            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct TIMEVAL {
                pub tv_sec: i32,
                pub tv_usec: i32,
            }

            #[link(name = "ws2_32")]
            unsafe extern "system" {
                pub fn WSAStartup(wVersionRequested: u16, lpWSAData: *mut WSADATA) -> i32;
                pub fn WSACleanup() -> i32;
                pub fn WSAGetLastError() -> i32;
                pub fn socket(af: i32, kind: i32, protocol: i32) -> SOCKET;
                pub fn closesocket(s: SOCKET) -> i32;
                pub fn connect(s: SOCKET, name: *const c_void, namelen: i32) -> i32;
                pub fn ioctlsocket(s: SOCKET, cmd: i32, argp: *mut u32) -> i32;
                pub fn getsockopt(s: SOCKET, level: i32, optname: i32, optval: *mut i8, optlen: *mut i32) -> i32;
                pub fn select(nfds: i32, readfds: *mut FD_SET, writefds: *mut FD_SET, exceptfds: *mut FD_SET, timeout: *const TIMEVAL) -> i32;
                pub fn send(s: SOCKET, buf: *const u8, len: i32, flags: i32) -> i32;
                pub fn recv(s: SOCKET, buf: *mut u8, len: i32, flags: i32) -> i32;
            }
        }
    }

    pub mod UI {
        pub mod Input {
            pub mod XboxController {
                pub const XUSER_MAX_COUNT: u32 = 4;
                pub const BATTERY_TYPE_DISCONNECTED: u8 = 0;
                pub const BATTERY_TYPE_WIRED: u8 = 1;
                pub const BATTERY_TYPE_ALKALINE: u8 = 2;
                pub const BATTERY_TYPE_NIMH: u8 = 3;
                pub const BATTERY_LEVEL_EMPTY: u8 = 0;
                pub const BATTERY_LEVEL_LOW: u8 = 1;
                pub const BATTERY_LEVEL_MEDIUM: u8 = 2;
                pub const BATTERY_LEVEL_FULL: u8 = 3;
                pub const BATTERY_DEVTYPE_GAMEPAD: u8 = 0;

                #[repr(C)]
                #[derive(Clone, Copy, Default)]
                pub struct XINPUT_GAMEPAD {
                    pub wButtons: u16,
                    pub bLeftTrigger: u8,
                    pub bRightTrigger: u8,
                    pub sThumbLX: i16,
                    pub sThumbLY: i16,
                    pub sThumbRX: i16,
                    pub sThumbRY: i16,
                }

                #[repr(C)]
                #[derive(Clone, Copy, Default)]
                pub struct XINPUT_STATE {
                    pub dwPacketNumber: u32,
                    pub Gamepad: XINPUT_GAMEPAD,
                }

                #[repr(C)]
                #[derive(Clone, Copy, Default)]
                pub struct XINPUT_BATTERY_INFORMATION {
                    pub BatteryType: u8,
                    pub BatteryLevel: u8,
                }

                #[link(name = "xinput1_4")]
                unsafe extern "system" {
                    pub fn XInputGetState(dwUserIndex: u32, pState: *mut XINPUT_STATE) -> u32;
                    pub fn XInputGetBatteryInformation(
                        dwUserIndex: u32,
                        devType: u8,
                        pBatteryInformation: *mut XINPUT_BATTERY_INFORMATION,
                    ) -> u32;
                }
            }
        }
    }
}
