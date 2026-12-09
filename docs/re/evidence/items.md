# The evidence of docs/re/items.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## The Collect button's pressed image

**Seen** 2026-12-09 for #4763 under the driver of #448 (a Seraphim's new game on bronze at the start, 50,39):
- the probes: the button's press `0x72B61D` with its flags `+0x10`; the hero's test `0x530C9F` with its AI's state and action, and its sending of the message `0x530D20`; the kernel's queueing `0x8094B7` with the due time and the delay; its update's tests `0x80925F` and deliveries `0x80926F` with the due time and the clock;
  the controls' receive `0x731D2C` with the message's kind and flag and the control's flags; the world's tick `0x60F130`; the engine's sender `0x618BA1`;
- the clicks by the driver at the button's middle, (514, 756), some followed by a frame asked at each of the next 6 to 14 flips, the button's 36 × 26 pixels cropped from each and compared;
- four presses that the hero did not refuse, idle or striking in the AI's state 0: each set the flag `0x10` of the flags `0x8000005` among a tick's deliveries, and the hero queued the message in the same tick, due 0.150000 s after the frame's clock;
- the message reached the button 266, 233, 233 and 199 ms after the press, at the second tick after it where the ticks were traced (100 to 133 ms apart), and found the flags `0x8000015`;
- the frames showed the image 135 from the frame after the press's tick to the frame of the message's tick and 134 at the next, 8 and 7 frames under the frames' capture, which held the game near 30 frames a second;
- a press while the hero walked to strike a goblin (the AI's state 4, its action 0): the hero sent nothing, and the button stayed down 3.1 s and 174 frames, until the next press found the flags `0x8000015`, cleared the flag and sent nothing; the press after it, the hero still in the state 4, left it down again;
- the key A three times: the engine's sender and the hero's message each time, no press of the button; the messages came 217, 233 and about 216 ms later, the first finding the button that the refused press had left down and letting it up (135 to 134 in the frames), the others finding it up (`0x8000005`), the frames unchanged.

The claims it bears: docs/re/items.md, "The automatic pick-up (the AI's state 12)".
