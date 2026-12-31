  // The page scrolled to its end, and on for as long as it grows as it is: one that loads its next part when a person comes near the end
  // is read whole. One that never ends is left at 60,000 pixels, or after twenty seconds.
  const nmtHigh = () => Math.max(document.body ? document.body.scrollHeight : 0, document.documentElement.scrollHeight);
  const nmtWhole = async () => {
    const rests = ms => new Promise(r => setTimeout(r, ms));
    const until = Date.now() + 20000;
    let y = 0;
    while (y < 60000 && Date.now() < until) {
      if (y < nmtHigh()) { scrollTo(0, y); await rests(120); y += Math.max(400, innerHeight * 0.8); continue; }
      const was = nmtHigh();
      scrollTo(0, was);
      for (let i = 0; i < 10 && nmtHigh() === was; i++) await rests(100);
      if (nmtHigh() === was) break;
    }
    window.__nmtWhole = nmtHigh();
  };
