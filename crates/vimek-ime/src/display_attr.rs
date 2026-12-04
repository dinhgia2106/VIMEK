//! Display attribute provider for VIMEK pre-edit underline styling.

use std::sync::atomic::{AtomicU32, Ordering};
use vimek_ime_proto::GUID_VIMEK_DISPLAY_ATTR_INPUT_U128;
use windows::core::{implement, BOOL, Result, BSTR, GUID};
use windows::Win32::Foundation::{E_INVALIDARG, S_FALSE};
use windows::Win32::UI::TextServices::{
    IEnumTfDisplayAttributeInfo, IEnumTfDisplayAttributeInfo_Impl, ITfDisplayAttributeInfo,
    ITfDisplayAttributeInfo_Impl, TF_ATTR_INPUT, TF_CT_NONE, TF_DA_COLOR, TF_DISPLAYATTRIBUTE,
    TF_LS_DOT,
};

pub const GUID_VIMEK_DISPLAY_ATTR_INPUT: GUID = GUID::from_u128(GUID_VIMEK_DISPLAY_ATTR_INPUT_U128);

#[implement(ITfDisplayAttributeInfo)]
pub struct VimekDisplayAttrInfo;

impl VimekDisplayAttrInfo {
    pub fn new() -> Self {
        crate::add_ref();
        Self
    }
}

impl Drop for VimekDisplayAttrInfo {
    fn drop(&mut self) {
        crate::release_ref();
    }
}

impl ITfDisplayAttributeInfo_Impl for VimekDisplayAttrInfo_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        Ok(GUID_VIMEK_DISPLAY_ATTR_INPUT)
    }

    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from("VIMEK Input"))
    }

    fn GetAttributeInfo(&self, pda: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        if pda.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe {
            *pda = TF_DISPLAYATTRIBUTE {
                crText: TF_DA_COLOR { r#type: TF_CT_NONE, ..Default::default() },
                crBk: TF_DA_COLOR { r#type: TF_CT_NONE, ..Default::default() },
                lsStyle: TF_LS_DOT,
                fBoldLine: BOOL(0),
                crLine: TF_DA_COLOR { r#type: TF_CT_NONE, ..Default::default() },
                bAttr: TF_ATTR_INPUT,
            };
        }
        Ok(())
    }

    fn SetAttributeInfo(&self, _pda: *const TF_DISPLAYATTRIBUTE) -> Result<()> {
        Ok(())
    }

    fn Reset(&self) -> Result<()> {
        Ok(())
    }
}

#[implement(IEnumTfDisplayAttributeInfo)]
pub struct VimekEnumDisplayAttrInfo {
    index: AtomicU32,
}

impl VimekEnumDisplayAttrInfo {
    pub fn new() -> Self {
        crate::add_ref();
        Self {
            index: AtomicU32::new(0),
        }
    }
}

impl Drop for VimekEnumDisplayAttrInfo {
    fn drop(&mut self) {
        crate::release_ref();
    }
}

impl IEnumTfDisplayAttributeInfo_Impl for VimekEnumDisplayAttrInfo_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        crate::add_ref();
        let cloned = VimekEnumDisplayAttrInfo {
            index: AtomicU32::new(self.index.load(Ordering::Relaxed)),
        };
        Ok(cloned.into())
    }

    fn Next(
        &self,
        ulcount: u32,
        rginfo: *mut Option<ITfDisplayAttributeInfo>,
        pcfetched: *mut u32,
    ) -> Result<()> {
        if ulcount > 0 && rginfo.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let mut fetched = 0u32;
        if ulcount > 0 && self.index.load(Ordering::Relaxed) == 0 {
            self.index.store(1, Ordering::Relaxed);
            let info: ITfDisplayAttributeInfo = VimekDisplayAttrInfo::new().into();
            unsafe {
                rginfo.write(Some(info));
            }
            fetched = 1;
        }
        if !pcfetched.is_null() {
            unsafe {
                *pcfetched = fetched;
            }
        }
        if fetched == ulcount {
            Ok(())
        } else {
            Err(S_FALSE.into())
        }
    }

    fn Reset(&self) -> Result<()> {
        self.index.store(0, Ordering::Relaxed);
        Ok(())
    }

    fn Skip(&self, ulcount: u32) -> Result<()> {
        if ulcount == 0 {
            return Ok(());
        }
        if self.index.swap(1, Ordering::Relaxed) == 0 && ulcount == 1 {
            Ok(())
        } else {
            Err(S_FALSE.into())
        }
    }
}
