package net.minecraft.client.gui;

import net.minecraft.SharedConstants;
import org.lwjgl.glfw.GLFW;

public class TextBox extends GuiComponent {
    private final Font font;
    private final int x;
    private final int y;
    private final int w;
    private final int h;
    private String text;
    private int maxLength;
    private int tickCount;
    public boolean focused = false;
    public boolean active = true;
    private Screen screen;

    public TextBox(Screen screen, Font font, int x, int y, int w, int h, String msg) {
        this.screen = screen;
        this.font = font;
        this.x = x;
        this.y = y;
        this.w = w;
        this.h = h;
        this.setText(msg);
    }

    public void setText(String text) {
        this.text = text;
    }

    public String getText() {
        return this.text;
    }

    public void tick() {
        this.tickCount++;
    }

    public void keyPressed(char ch, int eventKey) {
        if (this.active && this.focused) {
            if (ch == '\t') {
                this.screen.focusNextBox();
            }

            if (ch == 22) {
                String msg = Screen.getClipboard();
                if (msg == null) {
                    msg = "";
                }

                int toAdd = 32 - this.text.length();
                if (toAdd > msg.length()) {
                    toAdd = msg.length();
                }

                if (toAdd > 0) {
                    this.text = this.text + msg.substring(0, toAdd);
                }
            }

            if (eventKey == GLFW.GLFW_KEY_BACKSPACE && this.text.length() > 0) {
                this.text = this.text.substring(0, this.text.length() - 1);
            }

            if (SharedConstants.acceptableLetters.indexOf(ch) >= 0 && (this.text.length() < this.maxLength || this.maxLength == 0)) {
                this.text = this.text + ch;
            }
        }
    }

    public void mouseClicked(int mx, int my, int buttonNum) {
        boolean hovered = this.active && mx >= this.x && mx < this.x + this.w && my >= this.y && my < this.y + this.h;
        this.setFocus(hovered);
    }

    public void setFocus(boolean focused) {
        if (focused && !this.focused) {
            this.tickCount = 0;
        }

        this.focused = focused;
    }

    public void render() {
        this.fill(this.x - 1, this.y - 1, this.x + this.w + 1, this.y + this.h + 1, -6250336);
        this.fill(this.x, this.y, this.x + this.w, this.y + this.h, -16777216);
        if (this.active) {
            boolean cursor = this.focused && this.tickCount / 6 % 2 == 0;
            this.drawString(this.font, this.text + (cursor ? "_" : ""), this.x + 4, this.y + (this.h - 8) / 2, 14737632);
        } else {
            this.drawString(this.font, this.text, this.x + 4, this.y + (this.h - 8) / 2, 7368816);
        }
    }

    public void setMaxLength(int maxLength) {
        this.maxLength = maxLength;
    }
}
