package net.minecraft.client.skins;

import java.awt.Desktop;
import java.io.File;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Button;
import net.minecraft.client.gui.Screen;
import net.minecraft.client.gui.ScrolledSelectionList;
import net.minecraft.client.gui.SmallButton;
import net.minecraft.client.locale.Language;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.locale.I18n;

public class TexturePackSelectScreen extends Screen {
    protected Screen lastScreen;
    private int updateIn = -1;
    private String instructions = "";
    private TexturePackSelectScreen.TexturePackSelectionList packList;

    public TexturePackSelectScreen(Screen lastScreen) {
        this.lastScreen = lastScreen;
    }

    public void init() {
        Language language = Language.getInstance();
        this.buttons.add(new SmallButton(5, this.width / 2 - 154, this.height - 48, language.getElement("texturePack.openFolder")));
        this.buttons.add(new SmallButton(6, this.width / 2 + 4, this.height - 48, language.getElement("gui.done")));
        this.minecraft.skins.updateList();
        this.instructions = new File(Minecraft.getWorkingDirectory(), "texturepacks").getAbsolutePath();
        this.packList = new TexturePackSelectScreen.TexturePackSelectionList();
        this.packList.init(this.buttons, 7, 8);
    }

    protected void buttonClicked(Button button) {
        if (button.active) {
            if (button.id == 5) {
                try {
                    File folder = new File(this.instructions);
                    folder.mkdirs();
                    Desktop.getDesktop().open(folder);
                } catch (Exception e) {
                    System.out.println("Cannot open " + this.instructions + ": " + e);
                }
            } else if (button.id == 6) {
                this.minecraft.textures.reloadAll();
                this.minecraft.setScreen(this.lastScreen);
            } else {
                this.packList.buttonClicked(button);
            }
        }
    }

    protected void mouseClicked(int x, int y, int buttonNum) {
        super.mouseClicked(x, y, buttonNum);
    }

    protected void mouseReleased(int x, int y, int buttonNum) {
        super.mouseReleased(x, y, buttonNum);
    }

    public void render(int xm, int ym, float a) {
        this.packList.render(xm, ym, a);
        if (this.updateIn <= 0) {
            this.minecraft.skins.updateList();
            this.updateIn += 20;
        }

        Language language = Language.getInstance();
        this.drawCenteredString(this.font, language.getElement("texturePack.title"), this.width / 2, 16, 16777215);
        this.drawCenteredString(this.font, language.getElement("texturePack.folderInfo"), this.width / 2 - 77, this.height - 26, 8421504);
        super.render(xm, ym, a);
    }

    public void tick() {
        super.tick();
        this.updateIn--;
    }

    class TexturePackSelectionList extends ScrolledSelectionList {
        public TexturePackSelectionList() {
            super(
                TexturePackSelectScreen.this.minecraft,
                TexturePackSelectScreen.this.width,
                TexturePackSelectScreen.this.height,
                32,
                TexturePackSelectScreen.this.height - 55 + 4,
                36
            );
        }

        protected int getNumberOfItems() {
            List all = TexturePackSelectScreen.this.minecraft.skins.getAll();
            return all.size();
        }

        protected void selectItem(int item, boolean doubleClick) {
            List all = TexturePackSelectScreen.this.minecraft.skins.getAll();
            TexturePackSelectScreen.this.minecraft.skins.selectSkin((TexturePack)all.get(item));
            TexturePackSelectScreen.this.minecraft.textures.reloadAll();
        }

        protected boolean isSelectedItem(int item) {
            List all = TexturePackSelectScreen.this.minecraft.skins.getAll();
            return TexturePackSelectScreen.this.minecraft.skins.selected == all.get(item);
        }

        protected int getMaxPosition() {
            return this.getNumberOfItems() * 36;
        }

        protected void renderBackground() {
            TexturePackSelectScreen.this.renderBackground();
        }

        protected void renderItem(int i, int x, int y, int h, Tesselator t) {
            TexturePack skin = TexturePackSelectScreen.this.minecraft.skins.getAll().get(i);
            skin.bindTexture(TexturePackSelectScreen.this.minecraft);
            RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
            t.begin();
            t.color(16777215);
            t.vertexUV(x, y + h, 0.0, 0.0, 1.0);
            t.vertexUV(x + 32, y + h, 0.0, 1.0, 1.0);
            t.vertexUV(x + 32, y, 0.0, 1.0, 0.0);
            t.vertexUV(x, y, 0.0, 0.0, 0.0);
            t.end();
            // The built-in pack's name and description are the game's own text, so they follow the language.
            boolean builtIn = skin instanceof DefaultTexturePack;
            String name = builtIn ? I18n.get("texturePack.default.name") : skin.name;
            String desc1 = builtIn ? I18n.get("texturePack.default.desc") : skin.desc1;
            TexturePackSelectScreen.this.drawString(TexturePackSelectScreen.this.font, name, x + 32 + 2, y + 1, 16777215);
            TexturePackSelectScreen.this.drawString(TexturePackSelectScreen.this.font, desc1, x + 32 + 2, y + 12, 8421504);
            TexturePackSelectScreen.this.drawString(TexturePackSelectScreen.this.font, skin.desc2, x + 32 + 2, y + 12 + 10, 8421504);
        }
    }
}
