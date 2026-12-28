# Controller loss on PC

With the original PC 1.3 input plugin a controller disconnect paused the
game on ControllerUnplugged.fng, preventing further driving by keyboard.
Constructor 0x5493A0 looks up the installed label 0x54EEFEC2 with the
controller number plus one and writes the message to object 0xB244CF71.
The installed package posts the Start release message (0xEBFCDA65),
which the handler at 0x549420 processes. The host retains its pause menu
and provides a keyboard way back. Neither depends on an input plugin.
