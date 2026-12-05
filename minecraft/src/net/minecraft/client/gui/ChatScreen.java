package net.minecraft.client.gui;

import net.minecraft.SharedConstants;
import net.minecraft.client.platform.Keyboard;
import org.lwjgl.glfw.GLFW;

public class ChatScreen extends Screen {
    protected String message = "";
    private int frame = 0;
    private static final String allowedChars = SharedConstants.acceptableLetters;

    public void init() {
        Keyboard.enableRepeatEvents(true);
    }

    public void removed() {
        Keyboard.enableRepeatEvents(false);
    }

    public void tick() {
        this.frame++;
    }

    /** The text typed so far. */
    public String getMessage() {
        return this.message;
    }

    protected void keyPressed(char ch, int eventKey) {
        if (eventKey == GLFW.GLFW_KEY_ESCAPE) {
            this.minecraft.setScreen(null);
        } else if (eventKey == GLFW.GLFW_KEY_ENTER || eventKey == GLFW.GLFW_KEY_KP_ENTER) {
            String msg = this.message.trim();
            if (msg.length() > 0) {
                String message = this.message.trim();
                if (!this.minecraft.runChatCommand(message)) {
                    this.minecraft.player.chat(message);
                }
            }

            this.minecraft.setScreen(null);
        } else {
            if (eventKey == GLFW.GLFW_KEY_BACKSPACE && this.message.length() > 0) {
                this.message = this.message.substring(0, this.message.length() - 1);
            }

            if (allowedChars.indexOf(ch) >= 0 && this.message.length() < 100) {
                this.message = this.message + ch;
            }
        }
    }

    public void render(int xm, int ym, float a) {
        this.fill(2, this.height - 14, this.width - 2, this.height - 2, Integer.MIN_VALUE);
        this.drawString(this.font, "> " + this.message + (this.frame / 6 % 2 == 0 ? "_" : ""), 4, this.height - 12, 14737632);
        super.render(xm, ym, a);
    }

    protected void mouseClicked(int x, int y, int buttonNum) {
        if (buttonNum == 0) {
            if (this.minecraft.gui.selectedName != null) {
                if (this.message.length() > 0 && !this.message.endsWith(" ")) {
                    this.message = this.message + " ";
                }

                this.message = this.message + this.minecraft.gui.selectedName;
                byte maxLength = 100;
                if (this.message.length() > maxLength) {
                    this.message = this.message.substring(0, maxLength);
                }
            } else {
                super.mouseClicked(x, y, buttonNum);
            }
        }
    }
}
