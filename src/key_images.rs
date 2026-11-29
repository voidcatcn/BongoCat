//! Embedded key artwork from the previous BongoCat model packages.

macro_rules! embedded_key_images {
    ($($name:literal => $path:literal),* $(,)?) => {
        &[$(($name, include_bytes!($path).as_slice())),*]
    };
}

pub static LEFT: &[(&str, &[u8])] = embedded_key_images!(
    "Alt" => "../assets/key-images/left/Alt.png",
    "AltGr" => "../assets/key-images/left/AltGr.png",
    "BackQuote" => "../assets/key-images/left/BackQuote.png",
    "Backspace" => "../assets/key-images/left/Backspace.png",
    "CapsLock" => "../assets/key-images/left/CapsLock.png",
    "Control" => "../assets/key-images/left/Control.png",
    "ControlLeft" => "../assets/key-images/left/ControlLeft.png",
    "ControlRight" => "../assets/key-images/left/ControlRight.png",
    "Delete" => "../assets/key-images/left/Delete.png",
    "Escape" => "../assets/key-images/left/Escape.png",
    "Fn" => "../assets/key-images/left/Fn.png",
    "KeyA" => "../assets/key-images/left/KeyA.png",
    "KeyB" => "../assets/key-images/left/KeyB.png",
    "KeyC" => "../assets/key-images/left/KeyC.png",
    "KeyD" => "../assets/key-images/left/KeyD.png",
    "KeyE" => "../assets/key-images/left/KeyE.png",
    "KeyF" => "../assets/key-images/left/KeyF.png",
    "KeyG" => "../assets/key-images/left/KeyG.png",
    "KeyH" => "../assets/key-images/left/KeyH.png",
    "KeyI" => "../assets/key-images/left/KeyI.png",
    "KeyJ" => "../assets/key-images/left/KeyJ.png",
    "KeyK" => "../assets/key-images/left/KeyK.png",
    "KeyL" => "../assets/key-images/left/KeyL.png",
    "KeyM" => "../assets/key-images/left/KeyM.png",
    "KeyN" => "../assets/key-images/left/KeyN.png",
    "KeyO" => "../assets/key-images/left/KeyO.png",
    "KeyP" => "../assets/key-images/left/KeyP.png",
    "KeyQ" => "../assets/key-images/left/KeyQ.png",
    "KeyR" => "../assets/key-images/left/KeyR.png",
    "KeyS" => "../assets/key-images/left/KeyS.png",
    "KeyT" => "../assets/key-images/left/KeyT.png",
    "KeyU" => "../assets/key-images/left/KeyU.png",
    "KeyV" => "../assets/key-images/left/KeyV.png",
    "KeyW" => "../assets/key-images/left/KeyW.png",
    "KeyX" => "../assets/key-images/left/KeyX.png",
    "KeyY" => "../assets/key-images/left/KeyY.png",
    "KeyZ" => "../assets/key-images/left/KeyZ.png",
    "Meta" => "../assets/key-images/left/Meta.png",
    "Num0" => "../assets/key-images/left/Num0.png",
    "Num1" => "../assets/key-images/left/Num1.png",
    "Num2" => "../assets/key-images/left/Num2.png",
    "Num3" => "../assets/key-images/left/Num3.png",
    "Num4" => "../assets/key-images/left/Num4.png",
    "Num5" => "../assets/key-images/left/Num5.png",
    "Num6" => "../assets/key-images/left/Num6.png",
    "Num7" => "../assets/key-images/left/Num7.png",
    "Num8" => "../assets/key-images/left/Num8.png",
    "Num9" => "../assets/key-images/left/Num9.png",
    "Return" => "../assets/key-images/left/Return.png",
    "Shift" => "../assets/key-images/left/Shift.png",
    "ShiftLeft" => "../assets/key-images/left/ShiftLeft.png",
    "ShiftRight" => "../assets/key-images/left/ShiftRight.png",
    "Slash" => "../assets/key-images/left/Slash.png",
    "Space" => "../assets/key-images/left/Space.png",
    "Tab" => "../assets/key-images/left/Tab.png",
);

pub static KEYBOARD_RIGHT: &[(&str, &[u8])] = embedded_key_images!(
    "DownArrow" => "../assets/key-images/keyboard-right/DownArrow.png",
    "LeftArrow" => "../assets/key-images/keyboard-right/LeftArrow.png",
    "RightArrow" => "../assets/key-images/keyboard-right/RightArrow.png",
    "UpArrow" => "../assets/key-images/keyboard-right/UpArrow.png",
);

pub static GAMEPAD_LEFT: &[(&str, &[u8])] = embedded_key_images!(
    "DPadDown" => "../assets/key-images/gamepad-left/DPadDown.png",
    "DPadLeft" => "../assets/key-images/gamepad-left/DPadLeft.png",
    "DPadRight" => "../assets/key-images/gamepad-left/DPadRight.png",
    "DPadUp" => "../assets/key-images/gamepad-left/DPadUp.png",
    "LeftTrigger" => "../assets/key-images/gamepad-left/LeftTrigger.png",
    "LeftTrigger2" => "../assets/key-images/gamepad-left/LeftTrigger2.png",
);

pub static GAMEPAD_RIGHT: &[(&str, &[u8])] = embedded_key_images!(
    "East" => "../assets/key-images/gamepad-right/East.png",
    "North" => "../assets/key-images/gamepad-right/North.png",
    "RightTrigger" => "../assets/key-images/gamepad-right/RightTrigger.png",
    "RightTrigger2" => "../assets/key-images/gamepad-right/RightTrigger2.png",
    "South" => "../assets/key-images/gamepad-right/South.png",
    "West" => "../assets/key-images/gamepad-right/West.png",
);
