.PHONY: build build-release test run install sudo-install version build-extension install-nvim test-nvim install-skills

# `scrippo` is a scrippo script (cli/scrippo.scrippo) compiled to bash, wrapping the
# `scrippo-core` Rust binary that sits next to it.
define wrapper
target/$(1)/scrippo-core -c cli/scrippo.scrippo > target/$(1)/scrippo.tmp
chmod 755 target/$(1)/scrippo.tmp
mv target/$(1)/scrippo.tmp target/$(1)/scrippo
endef

build:
	cargo build
	$(call wrapper,debug)

build-release:
	cargo build --release
	$(call wrapper,release)

build-extension:
	cd ./dev/vscode-ext && rm -f ./*.vsix && npm run build && mv ./*.vsix ./scriptopotamus.vsix

test:
	cargo test

test-nvim:
	nvim --headless -u NONE -l dev/nvim/test/run.lua

run: build
	target/debug/scrippo

INSTALL_DIR ?= $(HOME)/.local/bin

install: build-release
	mkdir -p "$(INSTALL_DIR)"
	install -m 755 target/release/scrippo-core "$(INSTALL_DIR)/scrippo-core"
	install -m 755 target/release/scrippo "$(INSTALL_DIR)/scrippo"
	ln -sfn scrippo "$(INSTALL_DIR)/scriptopotamus"

sudo-install: build-release
	sudo mkdir -p /usr/local/bin
	sudo install -m 755 target/release/scrippo-core /usr/local/bin/scrippo-core
	sudo install -m 755 target/release/scrippo /usr/local/bin/scrippo
	sudo ln -sfn scrippo /usr/local/bin/scriptopotamus

NVIM_PACK_DIR ?= $(or $(XDG_DATA_HOME),$(HOME)/.local/share)/nvim/site/pack/scriptopotamus/start

install-nvim:
	mkdir -p $(NVIM_PACK_DIR)
	ln -sfn $(CURDIR)/dev/nvim $(NVIM_PACK_DIR)/scrippo.nvim

SKILL_DIRS ?= $(HOME)/.claude/skills $(HOME)/.codex/skills $(HOME)/.cursor/skills $(HOME)/.agents/skills

install-skills:
	@for dir in $(SKILL_DIRS); do \
		mkdir -p "$$dir"; \
		for skill in $(CURDIR)/dev/skills/*/; do \
			name=$$(basename "$$skill"); \
			if [ -e "$$dir/$$name" ] && [ ! -L "$$dir/$$name" ]; then \
				echo "skip $$dir/$$name: exists and is not a symlink (remove it and re-run)"; \
				continue; \
			fi; \
			ln -sfn "$(CURDIR)/dev/skills/$$name" "$$dir/$$name"; \
			echo "$$dir/$$name -> $(CURDIR)/dev/skills/$$name"; \
		done; \
	done
