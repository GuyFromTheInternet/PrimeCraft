package net.minecraft.client.title;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.Charset;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.Date;
import java.util.Random;
import net.minecraft.client.gui.Button;
import net.minecraft.client.gui.JoinMultiplayerScreen;
import net.minecraft.client.gui.OptionsScreen;
import net.minecraft.client.gui.Screen;
import net.minecraft.client.gui.SelectWorldScreen;
import net.minecraft.client.locale.Language;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.skins.TexturePackSelectScreen;
import org.lwjgl.opengl.GL11;
import util.Mth;

public class TitleScreen extends Screen {
    private static final Random random = new Random();
    private float vo = 0.0F;
    private String splash = "missingno";
    private Button multiplayerButton;

    public TitleScreen() {
        try {
            ArrayList nearChunks = new ArrayList();
            BufferedReader br = new BufferedReader(
                new InputStreamReader(TitleScreen.class.getResourceAsStream("/title/splashes.txt"), Charset.forName("UTF-8"))
            );
            String s = "";

            while ((s = br.readLine()) != null) {
                s = s.trim();
                if (s.length() > 0) {
                    nearChunks.add(s);
                }
            }

            this.splash = (String)nearChunks.get(random.nextInt(nearChunks.size()));
        } catch (Exception e) {
        }
    }

    public void tick() {
        this.vo++;
    }

    protected void keyPressed(char eventCharacter, int eventKey) {
    }

    public void init() {
        Calendar instance = Calendar.getInstance();
        instance.setTime(new Date());
        if (instance.get(2) + 1 == 11 && instance.get(5) == 9) {
            this.splash = "Happy birthday, ez!";
        } else if (instance.get(2) + 1 == 6 && instance.get(5) == 1) {
            this.splash = "Happy birthday, Notch!";
        } else if (instance.get(2) + 1 == 12 && instance.get(5) == 24) {
            this.splash = "Merry X-mas!";
        } else if (instance.get(2) + 1 == 1 && instance.get(5) == 1) {
            this.splash = "Happy new year!";
        }

        Language language = Language.getInstance();
        int y = this.height / 4 + 48;
        this.buttons.add(new Button(1, this.width / 2 - 100, y, language.getElement("menu.singleplayer")));
        this.buttons.add(this.multiplayerButton = new Button(2, this.width / 2 - 100, y + 24, language.getElement("menu.multiplayer")));
        this.buttons.add(new Button(3, this.width / 2 - 100, y + 48, language.getElement("menu.mods")));
        if (this.minecraft.appletMode) {
            this.buttons.add(new Button(0, this.width / 2 - 100, y + 72, language.getElement("menu.options")));
        } else {
            this.buttons.add(new Button(0, this.width / 2 - 100, y + 72 + 12, 98, 20, language.getElement("menu.options")));
            this.buttons.add(new Button(4, this.width / 2 + 2, y + 72 + 12, 98, 20, language.getElement("menu.quit")));
        }

        if (this.minecraft.user == null) {
            this.multiplayerButton.active = false;
        }
    }

    protected void buttonClicked(Button button) {
        if (button.id == 0) {
            this.minecraft.setScreen(new OptionsScreen(this, this.minecraft.options));
        }

        if (button.id == 1) {
            this.minecraft.setScreen(new SelectWorldScreen(this));
        }

        if (button.id == 2) {
            this.minecraft.setScreen(new JoinMultiplayerScreen(this));
        }

        if (button.id == 3) {
            this.minecraft.setScreen(new TexturePackSelectScreen(this));
        }

        if (button.id == 4) {
            this.minecraft.stop();
        }
    }

    public void render(int xm, int ym, float a) {
        this.renderBackground();
        Tesselator t = Tesselator.instance;
        short logoWidth = 274;
        int xo = this.width / 2 - logoWidth / 2;
        byte yo = 30;
        GL11.glColor4f(1.0F, 1.0F, 1.0F, 1.0F);
        this.blitImage(this.minecraft.textures, "/textures/gui/title/minecraft.png", 310, 44, 0, 0, xo, yo, 310, 44);
        t.color(16777215);
        GL11.glPushMatrix();
        GL11.glTranslatef(this.width / 2 + 90, 70.0F, 0.0F);
        GL11.glRotatef(-20.0F, 0.0F, 0.0F, 1.0F);
        float ss = 1.8F - Mth.abs(Mth.sin((float)(System.currentTimeMillis() % 1000L) / 1000.0F * (float) Math.PI * 2.0F) * 0.1F);
        ss = ss * 100.0F / (this.font.width(this.splash) + 32);
        GL11.glScalef(ss, ss, ss);
        this.drawCenteredString(this.font, this.splash, 0, -8, 16776960);
        GL11.glPopMatrix();
        this.drawString(this.font, "Minecraft Beta 1.7.3", 2, 2, 5263440);
        String str = "Copyright Mojang AB. Do not distribute.";
        this.drawString(this.font, str, this.width - this.font.width(str) - 2, this.height - 10, 16777215);
        super.render(xm, ym, a);
    }
}
