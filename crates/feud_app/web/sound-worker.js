// Makes the sounds away from the page, because a single one can take longer than a frame.
import { initSync, make_sound, sound_count } from "./feud_app.js";

onmessage = ({ data: module }) => {
  initSync({ module });
  for (let number = 0; number < sound_count(); number += 1) {
    const samples = make_sound(number);
    postMessage([number, samples], [samples.buffer]);
  }
  close();
};
