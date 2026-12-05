package net.minecraft.client.gui;

import net.minecraft.client.locale.Language;
import net.minecraft.client.multiplayer.ClientConnection;
import net.minecraft.client.multiplayer.MultiplayerLocalPlayer;
import net.minecraft.client.platform.Keyboard;
import net.minecraft.network.packet.PlayerCommandPacket;
import org.lwjgl.glfw.GLFW;

public class InBedScreen extends ChatScreen {
    public void init() {
        Keyboard.enableRepeatEvents(true);
        Language language = Language.getInstance();
        this.buttons.add(new Button(1, this.width / 2 - 100, this.height - 40, language.getElement("multiplayer.stopSleeping")));
    }

    public void removed() {
        Keyboard.enableRepeatEvents(false);
    }

    protected void keyPressed(char eventCharacter, int eventKey) {
        if (eventKey == GLFW.GLFW_KEY_ESCAPE) {
            this.sendWakeUp();
        } else if (eventKey == GLFW.GLFW_KEY_ENTER || eventKey == GLFW.GLFW_KEY_KP_ENTER) {
            String s = this.message.trim();
            if (s.length() > 0) {
                this.minecraft.player.chat(this.message.trim());
            }

            this.message = "";
        } else {
            super.keyPressed(eventCharacter, eventKey);
        }
    }

    public void render(int xm, int ym, float a) {
        super.render(xm, ym, a);
    }

    protected void buttonClicked(Button button) {
        if (button.id == 1) {
            this.sendWakeUp();
        } else {
            super.buttonClicked(button);
        }
    }

    private void sendWakeUp() {
        if (this.minecraft.player instanceof MultiplayerLocalPlayer) {
            ClientConnection connection = ((MultiplayerLocalPlayer)this.minecraft.player).connection;
            connection.send(new PlayerCommandPacket(this.minecraft.player, 3));
        }
    }
}
