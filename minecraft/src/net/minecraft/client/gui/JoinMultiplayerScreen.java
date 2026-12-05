package net.minecraft.client.gui;

import net.minecraft.client.locale.Language;
import net.minecraft.client.multiplayer.ConnectScreen;
import net.minecraft.client.platform.Keyboard;

public class JoinMultiplayerScreen extends Screen {
    private Screen lastScreen;
    private TextBox addressBox;

    public JoinMultiplayerScreen(Screen lastScreen) {
        this.lastScreen = lastScreen;
    }

    public void tick() {
        this.addressBox.tick();
    }

    public void init() {
        Language language = Language.getInstance();
        Keyboard.enableRepeatEvents(true);
        this.buttons.clear();
        this.buttons.add(new Button(0, this.width / 2 - 100, this.height / 4 + 96 + 12, language.getElement("multiplayer.connect")));
        this.buttons.add(new Button(1, this.width / 2 - 100, this.height / 4 + 120 + 12, language.getElement("gui.cancel")));
        String msg = this.minecraft.options.lastMpIp.replaceAll("_", ":");
        this.buttons.get(0).active = msg.length() > 0;
        this.addressBox = new TextBox(this, this.font, this.width / 2 - 100, this.height / 4 - 10 + 50 + 18, 200, 20, msg);
        this.addressBox.focused = true;
        this.addressBox.setMaxLength(128);
    }

    public void removed() {
        Keyboard.enableRepeatEvents(false);
    }

    protected void buttonClicked(Button button) {
        if (button.active) {
            if (button.id == 1) {
                this.minecraft.setScreen(this.lastScreen);
            } else if (button.id == 0) {
                String s = this.addressBox.getText().trim();
                this.minecraft.options.lastMpIp = s.replaceAll(":", "_");
                this.minecraft.options.save();
                String[] parts = s.split(":");
                if (s.startsWith("[")) {
                    int index = s.indexOf("]");
                    if (index > 0) {
                        String s2 = s.substring(1, index);
                        String port = s.substring(index + 1).trim();
                        if (port.startsWith(":") && port.length() > 0) {
                            port = port.substring(1);
                            parts = new String[]{s2, port};
                        } else {
                            parts = new String[]{s2};
                        }
                    }
                }

                if (parts.length > 2) {
                    parts = new String[]{s};
                }

                this.minecraft.setScreen(new ConnectScreen(this.minecraft, parts[0], parts.length > 1 ? this.parseInt(parts[1], 25565) : 25565));
            }
        }
    }

    private int parseInt(String str, int def) {
        try {
            return Integer.parseInt(str.trim());
        } catch (Exception e) {
            return def;
        }
    }

    protected void keyPressed(char ch, int eventKey) {
        this.addressBox.keyPressed(ch, eventKey);
        if (ch == '\r') {
            this.buttonClicked(this.buttons.get(0));
        }

        this.buttons.get(0).active = this.addressBox.getText().length() > 0;
    }

    protected void mouseClicked(int x, int y, int buttonNum) {
        super.mouseClicked(x, y, buttonNum);
        this.addressBox.mouseClicked(x, y, buttonNum);
    }

    public void render(int xm, int ym, float a) {
        Language language = Language.getInstance();
        this.renderBackground();
        this.drawCenteredString(this.font, language.getElement("multiplayer.title"), this.width / 2, this.height / 4 - 60 + 20, 16777215);
        this.drawString(this.font, language.getElement("multiplayer.info1"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 0, 10526880);
        this.drawString(this.font, language.getElement("multiplayer.info2"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 9, 10526880);
        this.drawString(this.font, language.getElement("multiplayer.ipinfo"), this.width / 2 - 140, this.height / 4 - 60 + 60 + 36, 10526880);
        this.addressBox.render();
        super.render(xm, ym, a);
    }
}
