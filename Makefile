# Build and install SpaceShooter on this computer.
#
#   make install     build a release and install it
#   make uninstall   remove it again (saved scores and AI profiles in
#                    ~/.space_shooter are kept)
#
# macOS installs SpaceShooter.app into APPDIR (default /Applications).
# Linux installs into PREFIX (default ~/.local): the game in
# share/spaceshooter, a `spaceshooter` command in bin and a menu entry.

VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OS := $(shell uname -s)
APPDIR ?= /Applications
PREFIX ?= $(HOME)/.local

.PHONY: build install uninstall

build:
	cargo build --release --locked

ifeq ($(OS),Darwin)
install: build
	packaging/package.sh app $(VERSION)
	rm -rf "$(APPDIR)/SpaceShooter.app"
	mkdir -p "$(APPDIR)"
	ditto dist/SpaceShooter.app "$(APPDIR)/SpaceShooter.app"
	@echo "Installed SpaceShooter $(VERSION) in $(APPDIR)/SpaceShooter.app"

uninstall:
	rm -rf "$(APPDIR)/SpaceShooter.app"
	@echo "Removed $(APPDIR)/SpaceShooter.app"
else
install: build
	rm -rf "$(PREFIX)/share/spaceshooter"
	mkdir -p "$(PREFIX)/share/spaceshooter" "$(PREFIX)/bin" \
		"$(PREFIX)/share/applications" "$(PREFIX)/share/icons/hicolor/256x256/apps"
	cp target/release/space_shooter "$(PREFIX)/share/spaceshooter/spaceshooter"
	tar --exclude='*.blend1' -cf - assets | tar -xf - -C "$(PREFIX)/share/spaceshooter"
	ln -sf "$(PREFIX)/share/spaceshooter/spaceshooter" "$(PREFIX)/bin/spaceshooter"
	cp assets/icon/icon.png "$(PREFIX)/share/icons/hicolor/256x256/apps/spaceshooter.png"
	sed "s|@EXEC@|$(PREFIX)/bin/spaceshooter|" packaging/spaceshooter.desktop \
		> "$(PREFIX)/share/applications/spaceshooter.desktop"
	@echo "Installed SpaceShooter $(VERSION); run it with spaceshooter"

uninstall:
	rm -rf "$(PREFIX)/share/spaceshooter"
	rm -f "$(PREFIX)/bin/spaceshooter" "$(PREFIX)/share/applications/spaceshooter.desktop" \
		"$(PREFIX)/share/icons/hicolor/256x256/apps/spaceshooter.png"
	@echo "Removed SpaceShooter from $(PREFIX)"
endif
