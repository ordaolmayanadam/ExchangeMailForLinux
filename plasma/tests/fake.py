#!/usr/bin/env python3
"""The app's end of the session bus for the widget's window test: answers with made-up events, and does what the test
asks of it over `….Test1` (Set: how it answers; Asked: what was asked). Usage: fake.py <bus name>"""
import datetime
import json
import sys

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

CALENDAR = "io.github.ordaolmayanadam.Postaci.Calendar1"
PATH = "/io/github/ordaolmayanadam/Postaci/Calendar"
XML = f"""<node><interface name="{CALENDAR}">
<method name="ListEvents"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="out"/></method>
<method name="ShowEvent"><arg type="s" direction="in"/><arg type="s" direction="in"/></method>
<method name="ShowDay"><arg type="s" direction="in"/><arg type="s" direction="in"/></method>
<property name="PanelAllowed" type="b" access="read"/><signal name="Changed"/></interface>
<interface name="io.github.ordaolmayanadam.Test1"><method name="Set"><arg type="s" direction="in"/></method><method name="Asked"><arg type="s" direction="out"/></method>
<method name="Leave"/><method name="Return"/></interface></node>"""

mode, asked, waiting, owner = "on", [], [], 0


def events():
    now = datetime.datetime.now().astimezone()
    day = now.replace(hour=0, minute=0, second=0, microsecond=0)
    hour = datetime.timedelta(hours=1)
    # The next meeting is "yakin", whatever the hour the test runs in.
    morning, afternoon = (6 if now.hour == 8 else 9), (18 if now.hour == 14 else 15)

    def event(id, title, start, end, **more):
        return {"id": id, "title": title, "start": start.isoformat(), "end": end.isoformat(), "all_day": False, "location": "",
                "status": "busy", "my_response": "accepted", "is_meeting": True, "is_recurring": False, "is_cancelled": False,
                "is_private": False} | more

    given = [
        event("tam", "Bütçe haftası", day, day + datetime.timedelta(days=3), all_day=True, status="free"),
        event("html", "<b>Planlama</b> & <img src='http://127.0.0.1:9/x.png'>", day + morning * hour, day + (morning + 1) * hour, location="<i>Oda 3</i>"),
        event("yakin", "Haftalık değerlendirme", now + hour / 6, now + hour, location="Büyük toplantı odası, 4. kat"),
        event("belki", "Ürün görüşmesi", day + afternoon * hour, day + (afternoon + 1) * hour, my_response="tentative"),
        event("iptal", "İptal edilen", day + 11 * hour, day + 12 * hour, is_cancelled=True),
        event("ret", "Reddedilen", day + 11 * hour, day + 12 * hour, my_response="declined"),
        event("ozel", "Özel etkinlik", day + datetime.timedelta(days=1, hours=13), day + datetime.timedelta(days=1, hours=14), is_private=True),
    ]
    if mode == "more":
        given.append(event("yeni", "Yeni gelen", day + 17 * hour, day + 18 * hour))
    return json.dumps({"events": given, "truncated": False})


def reply(answer):
    if mode in ("SignedOut", "Offline", "Disabled"):
        answer.return_dbus_error(f"io.github.ordaolmayanadam.Postaci.Error.{mode}", mode)
    else:
        answer.return_value(GLib.Variant("(s)", ("bozuk" if mode == "broken" else events(),)))


def call(connection, sender, path, interface, method, args, answer):
    global mode, owner
    args = args.unpack()
    if interface.endswith(".Test1"):
        if method == "Asked":
            answer.return_value(GLib.Variant("(s)", (json.dumps(asked),)))
            asked.clear()
            return
        if method == "Leave":
            Gio.bus_unown_name(owner)
        elif method == "Return":
            owner = Gio.bus_own_name_on_connection(connection, name, Gio.BusNameOwnerFlags.NONE, None, None)
        else:
            mode = args[0]
            for held in waiting:  # late, as from a slow server
                reply(held)
            waiting.clear()
            connection.emit_signal(None, PATH, CALENDAR, "Changed", None)
        answer.return_value(None)
        return
    asked.append([method, *args])
    if method != "ListEvents":
        answer.return_value(None)
    elif mode == "slow":
        waiting.append(answer)  # until the next Set
    else:
        reply(answer)


def read(connection, sender, path, interface, name):
    return GLib.Variant("b", mode != "off")


name = sys.argv[1]
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
for interface in Gio.DBusNodeInfo.new_for_xml(XML).interfaces:
    bus.register_object(PATH, interface, call, read, None)
Gio.bus_own_name_on_connection(bus, "io.github.ordaolmayanadam.Test", Gio.BusNameOwnerFlags.NONE, None, None)
owner = Gio.bus_own_name_on_connection(bus, name, Gio.BusNameOwnerFlags.NONE, None, None)
GLib.MainLoop().run()
