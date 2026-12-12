# Kiwi Weather

A weather app for the Linux desktop, written in Rust with GTK 4 and libadwaita. The layout follows macOS Weather: a grid of cards over a sky that moves with the current conditions.

![Kiwi Weather showing the forecast for Riga](data/screenshots/main.png)

## What it does

Each saved city gets an hourly forecast (temperature, precipitation or wind), a 10-day forecast, and cards for wind, UV index, sunrise and sunset, moon phase, precipitation, visibility, humidity, pressure and feels-like temperature.

Click a card for more. Most cards open a day-by-day view with an hourly chart, a short summary and a comparison with the day before. Sunrise shows the sun's path and how daylight changes over the year. Moon has a monthly phase calendar.

The Averages card compares today with the same dates over the last ten years, using Open-Meteo's historical archive. That history is downloaded once per city and cached.

The background is drawn in code: clouds, rain, snow, hail, fog, stars and lightning. Lightning is a soft flash, never a strobe. If animations are turned off in your system settings, the sky stays still.

Also: metric or imperial units, optional current location, running in the background and starting on login.

## Top bar and date menu

On KDE Plasma, "Show in Top Bar" puts the current conditions and temperature in the system tray.

GNOME has no tray of its own. With the [Kiwi](https://extensions.gnome.org/extension/8276/kiwi-is-not-apple/) extension installed, Kiwi Weather gets a top bar button with the icon and temperature. It can also replace GNOME's weather section in the date menu with the next five hours of temperature, precipitation or wind. Without Kiwi, a tray extension such as AppIndicator Support is enough for the top bar icon.

Both options are in Preferences. While the top bar icon is on, closing the window keeps the app running.

## Building and installing

There are no prebuilt packages yet, so build it yourself. You need Rust 1.92 or newer, plus GTK 4.14+ and libadwaita 1.7+ with their development files:

```sh
sudo dnf install gtk4-devel libadwaita-devel        # Fedora
sudo apt install libgtk-4-dev libadwaita-1-dev      # Debian, Ubuntu
sudo pacman -S gtk4 libadwaita                      # Arch
```

Then:

```sh
git clone https://github.com/kem-a/kiwiweather.git
cd kiwiweather
./install.sh
```

`install.sh` builds a release binary and installs it, with the desktop file, metainfo and icons, under `~/.local`. Set `PREFIX` to install somewhere else.

### AppImage

`scripts/make-anyimage.sh` builds a portable AppImage that should run on most distributions. It does the build inside an Arch Linux container, so it needs podman unless you are on Arch already. The result ends up in `build-anyimage/dist/`.

`scripts/make-appimage.sh` is the quick variant. It packages an existing `cargo build --release` and uses the GTK and libadwaita installed on the host.

## Privacy

Weather data comes from [Open-Meteo](https://open-meteo.com). No account or API key is needed. The only things that leave your machine are the coordinates of your cities and what you type into the city search.

"Use My Location" is off by default. When you turn it on, it goes through the XDG Location portal, asks for city-level accuracy and rounds the position to about 1 km. There is no reverse geocoding.

Cities and settings are stored in `~/.config/kiwi-weather/`, cached history in `~/.cache/kiwi-weather/`.

## Development

```sh
cargo run
cargo test
```

A few environment variables help when working on the UI:

- `WF_FIXTURE=file.json` shows a saved forecast instead of calling the API. `tests/fixtures/forecast.json` is one.
- `WF_ARCHIVE_FIXTURE=file.json` does the same for the ten-year history, for example `tests/fixtures/archive-riga.json`.
- `WF_SCREENSHOT=out.png` renders the window to a PNG and quits.
- `WF_SIZE=WxH` sets the starting window size.
- `WF_FAKE_LOCATION=lat,lon` stands in for the location portal.

## Credits

Weather data by [Open-Meteo.com](https://open-meteo.com), licensed under CC BY 4.0. Weather icons from [Meteocons](https://github.com/basmilius/weather-icons) by Bas Milius, MIT licensed (see `assets/icons/LICENSE-meteocons`).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
