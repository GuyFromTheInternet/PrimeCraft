package net.minecraft.client.gui.inventory;

import net.minecraft.SharedConstants;
import net.minecraft.client.gui.Button;
import net.minecraft.client.gui.Screen;
import net.minecraft.client.platform.Keyboard;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.tileentity.TileEntityRenderDispatcher;
import net.minecraft.locale.I18n;
import net.minecraft.network.packet.SignUpdatePacket;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.SignTileEntity;
import org.lwjgl.glfw.GLFW;

public class TextEditScreen extends Screen {
    protected String title = I18n.get("sign.edit");
    private SignTileEntity sign;
    private int frame;
    private int line = 0;
    private static final String allowedChars = SharedConstants.acceptableLetters;

    public TextEditScreen(SignTileEntity sign) {
        this.sign = sign;
    }

    public void init() {
        this.buttons.clear();
        Keyboard.enableRepeatEvents(true);
        this.buttons.add(new Button(0, this.width / 2 - 100, this.height / 4 + 120, I18n.get("gui.done")));
    }

    public void removed() {
        Keyboard.enableRepeatEvents(false);
        if (this.minecraft.level.isOnline) {
            this.minecraft.getConnection().send(new SignUpdatePacket(this.sign.x, this.sign.y, this.sign.z, this.sign.messages));
        }
    }

    public void tick() {
        this.frame++;
    }

    protected void buttonClicked(Button button) {
        if (button.active) {
            if (button.id == 0) {
                this.sign.setChanged();
                this.minecraft.setScreen(null);
            }
        }
    }

    protected void keyPressed(char ch, int eventKey) {
        if (eventKey == GLFW.GLFW_KEY_UP) {
            this.line = this.line - 1 & 3;
        }

        if (eventKey == GLFW.GLFW_KEY_DOWN || eventKey == GLFW.GLFW_KEY_ENTER || eventKey == GLFW.GLFW_KEY_KP_ENTER) {
            this.line = this.line + 1 & 3;
        }

        if (eventKey == GLFW.GLFW_KEY_BACKSPACE && this.sign.messages[this.line].length() > 0) {
            this.sign.messages[this.line] = this.sign.messages[this.line].substring(0, this.sign.messages[this.line].length() - 1);
        }

        if (allowedChars.indexOf(ch) >= 0 && this.sign.messages[this.line].length() < 15) {
            this.sign.messages[this.line] = this.sign.messages[this.line] + ch;
        }
    }

    public void render(int xm, int ym, float a) {
        this.renderBackground();
        this.drawCenteredString(this.font, this.title, this.width / 2, 40, 16777215);
        RenderSystem.pushMatrix();
        RenderSystem.translate(this.width / 2, 0.0F, 50.0F);
        float ss = 93.75F;
        RenderSystem.scale(-ss, -ss, -ss);
        RenderSystem.rotate(180.0F, 0.0F, 1.0F, 0.0F);
        Tile tile = this.sign.getTile();
        if (tile == Tile.sign) {
            float rot = this.sign.getData() * 360 / 16.0F;
            RenderSystem.rotate(rot, 0.0F, 1.0F, 0.0F);
            RenderSystem.translate(0.0F, -1.0625F, 0.0F);
        } else {
            int face = this.sign.getData();
            float rot = 0.0F;
            if (face == 2) {
                rot = 180.0F;
            }

            if (face == 4) {
                rot = 90.0F;
            }

            if (face == 5) {
                rot = -90.0F;
            }

            RenderSystem.rotate(rot, 0.0F, 1.0F, 0.0F);
            RenderSystem.translate(0.0F, -1.0625F, 0.0F);
        }

        if (this.frame / 6 % 2 == 0) {
            this.sign.selectedLine = this.line;
        }

        TileEntityRenderDispatcher.instance.render(this.sign, -0.5, -0.75, -0.5, 0.0F);
        this.sign.selectedLine = -1;
        RenderSystem.popMatrix();
        super.render(xm, ym, a);
    }
}
