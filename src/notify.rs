#[cfg(not(windows))]
pub fn finish(_: bool) {}
#[cfg(windows)]
pub use win::*;
#[cfg(windows)]
mod win {
    use super::super::*;
    use std::sync::Mutex;
    type H = isize;
    #[repr(C)]
    struct Flash {
        size: u32,
        window: H,
        flags: u32,
        count: u32,
        timeout: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn FlashWindowEx(info: *const Flash) -> i32;
        fn ShowWindowAsync(h:H,cmd:i32)->i32;
        fn IsIconic(h:H)->i32;
        fn SetForegroundWindow(h:H)->i32;
        fn GetForegroundWindow() -> H;
        fn GetWindowTextW(h: H, p: *mut u16, n: i32) -> i32;
        fn GetWindowThreadProcessId(h: H, p: *mut u32) -> u32;
        fn IsWindowVisible(h: H) -> i32;
        fn EnumWindows(cb: unsafe extern "system" fn(H, isize) -> i32, data: isize) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateEventW(attr:H,manual:i32,initial:i32,name:*const u16)->H;
        fn OpenEventW(access:u32,inherit:i32,name:*const u16)->H;
        fn SetEvent(h:H)->i32;
        fn WaitForSingleObject(h:H,ms:u32)->u32;
        fn CloseHandle(h:H)->i32;
        fn GetConsoleWindow() -> H;
        fn GetConsoleTitleW(buffer: *mut u16, n: u32) -> u32;
        fn SetConsoleTitleW(title: *const u16) -> i32;
    }
    // A second GUI launch signals this folder's owner without exposing the session URL.
    pub struct RestoreEvent(H);
    impl RestoreEvent {
        fn name()->Vec<u16>{
            use sha2::{Sha256,Digest};
            let path=setup::home().to_string_lossy().to_lowercase();
            format!("Local\\ReelFetch-{:x}\0",Sha256::digest(path.as_bytes())).encode_utf16().collect()
        }
        pub fn create()->Self{Self(unsafe{CreateEventW(0,0,0,Self::name().as_ptr())})}
        pub fn request()->bool{
            unsafe{
                let event=Self(OpenEventW(2,0,Self::name().as_ptr()));
                event.0!=0 && SetEvent(event.0)!=0
            }
        }
        pub fn pending(&self)->bool{self.0!=0 && unsafe{WaitForSingleObject(self.0,0)==0}}
    }
    impl Drop for RestoreEvent{
        fn drop(&mut self){if self.0!=0{unsafe{CloseHandle(self.0);}}}
    }
    pub fn show(minimize:bool)->bool{
        let (h,owner)=*WINDOW.lock().unwrap();
        if h==0 || owner==0{return false}
        unsafe{
            let mut pid=0;
            GetWindowThreadProcessId(h,&mut pid);
            let mut title=[0u16;256];
            let n=GetWindowTextW(h,title.as_mut_ptr(),256);
            if owner!=pid || IsWindowVisible(h)==0 || n<=0 ||
                !String::from_utf16_lossy(&title[..n as usize]).contains("ReelFetch-gui"){return false}
            if minimize{
                return ShowWindowAsync(h,6)!=0;
            }
            if IsIconic(h)!=0{ShowWindowAsync(h,9);}
            SetForegroundWindow(h);
            true
        }
    }
    static WINDOW: Mutex<(H, u32)> = Mutex::new((0, 0));
    unsafe extern "system" fn find(h: H, _: isize) -> i32 {
        let mut title = [0u16; 256];
        let n = GetWindowTextW(h, title.as_mut_ptr(), 256);
        let s = String::from_utf16_lossy(&title[..n as usize]);
        let tag = format!("{} [{}]", env!("CARGO_BIN_NAME"), std::process::id());
        if IsWindowVisible(h) != 0 && s.contains(&tag) {
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            *WINDOW.lock().unwrap() = (h, pid);
            return 0;
        }
        1
    }
    pub fn bind() -> bool {
        *WINDOW.lock().unwrap()=(0,0);
        unsafe {
            EnumWindows(find, 0);
        }
        WINDOW.lock().unwrap().0 != 0
    }
    // Pseudoconsoles have a hidden HWND. Match only a host that displays
    // this specific console's temporary title. Never guess from keyboard focus.
    pub fn console() {
        use std::io::IsTerminal;
        if !io::stdout().is_terminal() || jobs::State::read().is_ok_and(|s| s.quiet) {
            return;
        }
        unsafe {
            let h = GetConsoleWindow();
            if h == 0 || IsWindowVisible(h) != 0 {
                return;
            }
            let mut old = [0u16; 2048];
            let n = GetConsoleTitleW(old.as_mut_ptr(), 2048);
            if n == 0 || n >= 2047 {
                return;
            }
            let tag: Vec<u16> = format!("ReelFetch-terminal [{}]\0", std::process::id())
                .encode_utf16()
                .collect();
            if SetConsoleTitleW(tag.as_ptr()) != 0 {
                for _ in 0..5 {
                    std::thread::sleep(std::time::Duration::from_millis(25));
                    if bind() {
                        break;
                    }
                }
                SetConsoleTitleW(old.as_ptr());
            }
        }
    }
    pub fn finish(error: bool) {
        if live::cancelled() || jobs::State::read().is_ok_and(|s| s.quiet) {
            return;
        }
        unsafe {
            let h = if gui::enabled() || IsWindowVisible(GetConsoleWindow()) == 0 {
                let (h, id) = *WINDOW.lock().unwrap();
                let mut pid = 0;
                GetWindowThreadProcessId(h, &mut pid);
                if id != pid {
                    return;
                }
                h
            } else {
                GetConsoleWindow()
            };
            if h == 0 || IsWindowVisible(h) == 0 || h == GetForegroundWindow() {
                return;
            }
            // FLASHW_TRAY only. Never activate or flash indefinitely.
            FlashWindowEx(&Flash {
                size: std::mem::size_of::<Flash>() as u32,
                window: h,
                flags: 2,
                count: if error { 2 } else { 1 },
                timeout: 350,
            });
        }
    }
}
