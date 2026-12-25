#!/usr/bin/env python3
"""A plain window over the whole screen, holding the keyboard, until it is ended: what a night's soak puts the app behind."""
import tkinter

window = tkinter.Tk()
window.title("Something else")
window.geometry(f"{window.winfo_screenwidth()}x{window.winfo_screenheight()}+0+0")
window.configure(background="black")
window.attributes("-topmost", True)
window.after(200, window.focus_force)
window.mainloop()
