"""Tk workspace. Keep network IO off the main thread and discard stale session events."""
from queue import Empty, Queue
from threading import Thread
import json
import tkinter as tk
from tkinter import filedialog, ttk
from tkinter.scrolledtext import ScrolledText


def launch(session_class, check=False):
    root = tk.Tk()
    root.title("OIN Node · Portable")
    root.geometry("1060x680")
    root.minsize(880, 540)
    green, ink, paper = "#12634d", "#183631", "#fafaf7"
    root.configure(bg=paper)
    root.option_add("*Font", "TkDefaultFont")
    style = ttk.Style()
    style.theme_use("clam")
    style.configure(".", foreground=ink, background=paper, padding=5)
    style.configure("Title.TLabel", font=("TkDefaultFont", 16, "bold"))
    style.configure("Primary.TButton", foreground="white", background=green, padding=9)
    style.map("Primary.TButton", background=[("disabled", "#658779"), ("active", "#084634")])
    root.columnconfigure(1, weight=1)
    root.rowconfigure(1, weight=1)
    ttk.Label(root, text="◈  OIN Node", style="Title.TLabel").grid(row=0, column=0, padx=14, pady=14)
    status = tk.StringVar(value="Choose a trusted GGUF to get started.")
    ttk.Label(root, textvariable=status, wraplength=570).grid(row=0, column=1, columnspan=2, sticky="w")
    left, center, right = [ttk.Frame(root, padding=12) for _ in range(3)]
    for i, frame in enumerate([left, center, right]):
        frame.grid(row=1, column=i, sticky="nsew")
    ttk.Label(left, text="Models", style="Title.TLabel").pack(anchor="w")
    selected = tk.StringVar()
    file_label = tk.StringVar(value="No model selected")
    ttk.Label(left, textvariable=file_label, wraplength=155).pack(anchor="w", pady=8)

    def choose():
        path = filedialog.askopenfilename(filetypes=[("GGUF models", "*.gguf")])
        if path:
            selected.set(path)
            file_label.set(path.split("/")[-1])
            load.configure(state="normal")

    browse = ttk.Button(left, text="Choose local GGUF", command=choose)
    browse.pack(fill="x")
    ttk.Label(left, text="API sharing", style="Title.TLabel").pack(anchor="w", pady=(24, 4))
    share = tk.BooleanVar()
    toggle = ttk.Checkbutton(left, text="Allow local clients", variable=share)
    toggle.pack(anchor="w")
    hint = tk.StringVar(value="Access key stays private.")
    ttk.Label(left, textvariable=hint, wraplength=155).pack(anchor="w", pady=6)

    def copy_key():
        if active and active.running() and share.get():
            root.clipboard_clear()
            root.clipboard_append(active.token)
            status.set("Key copied. Clear clipboard history after pairing.")

    copy = ttk.Button(left, text="Copy API key", command=copy_key, state="disabled")
    copy.pack(fill="x")
    ttk.Label(left, text="Unload to revoke all local access and stop the server.",
              wraplength=155).pack(anchor="w")
    ttk.Label(right, text="Settings", style="Title.TLabel").pack(anchor="w")
    ttk.Label(right, text="Processor").pack(anchor="w")
    device = ttk.Combobox(right, values=("CPU", "CUDA"), state="readonly", width=15)
    device.current(0)
    device.pack(fill="x")

    def setting(label, value):
        ttk.Label(right, text=label).pack(anchor="w")
        entry = ttk.Entry(right, width=15)
        entry.insert(0, str(value))
        entry.pack(fill="x")
        return entry

    context = setting("Context tokens", 2048)
    threads = setting("CPU threads", 4)
    port = setting("Loopback port", 8443)
    load = ttk.Button(right, text="Load", style="Primary.TButton", state="disabled")
    load.pack(fill="x", pady=(14, 6))
    unload = ttk.Button(right, text="Unload", state="disabled")
    unload.pack(fill="x")
    maximum = setting("Output tokens", 128)
    temperature = setting("Temperature", 0.7)
    ttk.Label(center, text="Local chat", style="Title.TLabel").pack(anchor="w")
    history = ScrolledText(center, wrap="word", height=10, width=30, relief="flat",
                           bg=paper, fg=ink, padx=10, pady=12, state="disabled")
    history.pack(fill="both", expand=True)
    composer = tk.Text(center, wrap="word", height=4, width=24, padx=8, pady=8, relief="flat")
    composer.pack(fill="x", pady=8)
    send = ttk.Button(center, text="Send", style="Primary.TButton", state="disabled")
    send.pack(side="right")
    messages = []
    events = Queue()
    active = None

    def clear():
        messages.clear()
        history.configure(state="normal")
        history.delete("1.0", "end")
        history.configure(state="disabled")
        composer.delete("1.0", "end")

    new_chat = ttk.Button(center, text="New chat", command=clear)
    new_chat.pack(side="left")

    def reset():
        nonlocal active
        if active:
            active.close()
            active = None
        for widget in (copy, send, unload):
            widget.configure(state="disabled")
        for widget in (browse, context, threads, port, toggle, new_chat, load):
            widget.configure(state="normal")
        device.configure(state="readonly")
        hint.set("Access key stays private.")
        status.set("Offline · Session ended")
        clear()

    def background(session, task):
        try:
            events.put((session, task(), None))
        except (RuntimeError, OSError, ValueError, KeyError, IndexError):
            events.put((session, None, "Check the model, selected runtime, port and context budget."))

    def start():
        nonlocal active
        try:
            active = session_class(selected.get(), device.get().lower(), int(port.get()),
                                   int(context.get()), int(threads.get()))
        except (ValueError, OSError):
            status.set("Check GGUF, context (128–8192), threads (1–64) and port (1024–65535).")
            return
        for widget in (browse, context, threads, port, toggle, device, load):
            widget.configure(state="disabled")
        unload.configure(state="normal")
        status.set("Loading model…")
        Thread(target=background, args=(active, active.start), daemon=True).start()

    def submit():
        prompt = composer.get("1.0", "end").strip()
        if not prompt or not active:
            return
        try:
            limit, temp = int(maximum.get()), float(temperature.get())
            if not 1 <= limit <= 2048 or not 0 <= temp <= 2:
                raise ValueError()
        except ValueError:
            status.set("Use 1–2048 output tokens and a temperature between 0 and 2.")
            return
        turn = {"role": "user", "content": prompt}
        payload = {"model": "oin-local", "messages": [*messages, turn],
                   "max_tokens": limit, "temperature": temp}
        session = active

        def ask():
            code, data = session.call("/v1/chat/completions", payload)
            if code != 200:
                raise RuntimeError("Generation failed")
            answer = json.loads(data)["choices"][0]["message"]["content"]
            if not answer:
                raise RuntimeError("Empty output")
            return turn, answer

        send.configure(state="disabled")
        new_chat.configure(state="disabled")
        composer.configure(state="disabled")
        status.set("Generating locally…")
        Thread(target=background, args=(session, ask), daemon=True).start()

    def poll():
        try:
            session, reply, error = events.get_nowait()
        except Empty:
            if active and active.process and active.process.poll() is not None:
                reset()
                status.set("Engine stopped. Check your runtime or choose a smaller model.")
        else:
            if session is active:
                if error and not session.running():
                    reset()
                elif session.running():
                    send.configure(state="normal")
                    new_chat.configure(state="normal")
                    composer.configure(state="normal")
                    if share.get():
                        copy.configure(state="normal")
                        hint.set(f"http://127.0.0.1:{session.port}/v1")
                    if reply:
                        turn, answer = reply
                        messages.extend([turn, {"role": "assistant", "content": answer}])
                        history.configure(state="normal")
                        history.insert("end", f"You\n{turn['content']}\n\nAssistant\n{answer}\n\n")
                        history.see("end")
                        history.configure(state="disabled")
                        composer.delete("1.0", "end")
                    status.set(f"Ready · {device.get()} · {session.layers} GPU layers")
                if error:
                    status.set(error)
        root.after(120, poll)

    def close():
        reset()
        root.destroy()

    def stop():
        composer.configure(state="normal")
        reset()

    root.protocol("WM_DELETE_WINDOW", close)
    load.configure(command=start)
    unload.configure(command=stop)
    send.configure(command=submit)
    if check:
        root.update()
        root.destroy()
        print("PASS portable desktop opens")
        return
    poll()
    try:
        root.mainloop()
    finally:
        if active:
            active.close()
