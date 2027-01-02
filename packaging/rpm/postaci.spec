# Postacı's RPM, from the program built beforehand (packaging/rpm/build.sh): the files come in as sources.
%global debug_package %{nil}
%global app_id io.github.ordaolmayanadam.Postaci

Name:           postaci
Version:        %{pkg_version}
Release:        1%{?dist}
Summary:        Mail, calendar and contacts for on-premises Exchange
License:        MIT
URL:            https://github.com/ordaolmayanadam/ExchangeMailForLinux
ExclusiveArch:  x86_64

Source0:        postaci
Source1:        %{app_id}.desktop
Source2:        %{app_id}.metainfo.xml
Source3:        postaci.svg
Source4:        LICENSE
# The panel widget: a few text files, used where Plasma 6 is (nothing of KDE is required for them).
Source5:        plasmoid.tar

BuildRequires:  desktop-file-utils
BuildRequires:  appstream

%description
Postacı connects to an on-premises Exchange Server with EWS: mail with
conversations and search, writing with attachments and signatures, the
calendar with meeting invitations and reminders, and the address book.

%prep

%build

%install
install -Dm755 %{SOURCE0} %{buildroot}%{_bindir}/postaci
mkdir -p %{buildroot}%{_datadir}/applications
sed 's#@EXEC@#%{_bindir}/postaci#' %{SOURCE1} > %{buildroot}%{_datadir}/applications/%{app_id}.desktop
install -Dm644 %{SOURCE2} %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml
install -Dm644 %{SOURCE3} %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
install -Dm644 %{SOURCE4} %{buildroot}%{_licensedir}/%{name}/LICENSE

mkdir -p %{buildroot}%{_datadir}/plasma/plasmoids/%{app_id}.Calendar
tar -xf %{SOURCE5} -C %{buildroot}%{_datadir}/plasma/plasmoids/%{app_id}.Calendar

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop
appstreamcli validate --no-net %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml

%files
%license %{_licensedir}/%{name}/LICENSE
%{_bindir}/postaci
%{_datadir}/applications/%{app_id}.desktop
%{_metainfodir}/%{app_id}.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
%dir %{_datadir}/plasma
%dir %{_datadir}/plasma/plasmoids
%{_datadir}/plasma/plasmoids/%{app_id}.Calendar/

%changelog
* Sat Jan 02 2027 ordaolmayanadam - 1.6.0-1
- The sender stands out in the message list; the preview can take two lines
  (Settings, Appearance). Letters are no longer cut at the largest text size.

* Mon Dec 28 2026 ordaolmayanadam - 1.5.0-1
- Disarm links (Settings, Mail): links in messages open with noclick_ in
  their address, so the page does not load. Off until turned on.

* Mon Dec 28 2026 ordaolmayanadam - 1.4.0-1
- A person's card shows their day as a strip and their last three messages.
- Someone outside the company is looked up in your contacts, or added to them.
- An invitation to a meeting that has ended says so.

* Fri Dec 25 2026 ordaolmayanadam - 1.3.1-1
- New mail that passes the filter comes into a filtered list as it arrives.
- The keyboard shortcuts work after a click in the message's text as well.

* Thu Dec 24 2026 ordaolmayanadam - 1.3.0-1
- Command palette (Ctrl+K): finds commands, folders, settings and people as
  you type, moves the selected message to a folder, and searches the mail.

* Thu Dec 24 2026 ordaolmayanadam - 1.2.4-1
- Files can be dropped anywhere in the window for writing, and the attachment
  area is always there.
- The window opens as large as it was left; a recipient's name is in the
  middle of its pill.

* Thu Dec 24 2026 ordaolmayanadam - 1.2.3-1
- One left edge in the reading pane, the event details and the contacts;
  attachments are a line each, with Save all after them.
- Fainter lines between a conversation's messages; the buttons of a narrow
  reading pane stay in reach; attendees are listed by their answer.

* Wed Dec 23 2026 ordaolmayanadam - 1.2.2-1
- In the dark theme on a light desktop, message text without a color of its own
  is light, not black; the lower corner of Buzul is blue instead of green.
- In the panel widget, holidays are a small note under the date.
- Typing in the middle of the subject keeps the caret there and loses no letters.

* Wed Dec 23 2026 ordaolmayanadam - 1.2.1-1
- Empty folder is offered for Sent Items and one's own folders too; their messages
  move to Deleted Items.
- A panel widget for Plasma 6: a clock and calendar with the events of Postacı,
  when it is allowed in Settings (off by default); a click opens an event.

* Tue Dec 22 2026 ordaolmayanadam - 1.1.1-1
- After a message is deleted or moved the keyboard goes on to the next one, so
  Delete works again without a click; the Undo bar keeps an even gap at the bottom.

* Tue Dec 22 2026 ordaolmayanadam - 1.1.0-1
- Local AI agents can read the calendar through "postaci mcp" when it is allowed
  in Settings (off by default, read only, private events only as busy time).

* Tue Dec 22 2026 ordaolmayanadam - 1.0.4-1
- A meeting server alone in an event's location brings the Join button; snoozing
  and dismissing a reminder are sent to Exchange with the event's current version;
  packages for Fedora 44 and Debian.

* Tue Dec 22 2026 ordaolmayanadam - 1.0.3-1
- The window's shadow comes from the desktop theme and no longer darkens window
  previews; the person card opens once its details are in and never shows the
  last person first; scroll bars are easier to see.

* Tue Dec 22 2026 ordaolmayanadam - 1.0.2-1
- Fixes forwarding a message whose pictures the server refused, a compose window
  left behind the main window when quitting waits for it, and windows without a
  shadow over one another.

* Tue Dec 22 2026 ordaolmayanadam - 1.0.1-1
- Fixes: Enter on a mistyped date, a cancelled drag in the calendar, signing out
  while a message is sent, a password the keyring would not delete, meeting hosts
  left unsaved, and smaller ones.

* Mon Dec 21 2026 ordaolmayanadam - 1.0.0-1
- First release.
