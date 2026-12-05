package net.minecraft.client.gui;

import net.minecraft.client.Options;
import net.minecraft.client.locale.Language;

public class VideoSettingsScreen extends Screen {
    private Screen lastScreen;
    protected String title = "Video Settings";
    private Options options;
    private static Options.Option[] OPTIONS = new Options.Option[]{
        Options.Option.GRAPHICS,
        Options.Option.RENDER_DISTANCE,
        Options.Option.AMBIENT_OCCLUSION,
        Options.Option.GAMMA,
        Options.Option.BLOOM,
        Options.Option.FRAMERATE_LIMIT,
        Options.Option.ANAGLYPH,
        Options.Option.VIEW_BOBBING,
        Options.Option.GUI_SCALE,
        Options.Option.ANISOTROPY,
        Options.Option.LIGHT_POLLUTION,
        Options.Option.VSYNC
    };

    public VideoSettingsScreen(Screen lastScreen, Options options) {
        this.lastScreen = lastScreen;
        this.options = options;
    }

    public void init() {
        Language language = Language.getInstance();
        this.title = language.getElement("options.videoTitle");
        int position = 0;

        for (Options.Option item : OPTIONS) {
            if (!item.isProgress()) {
                this.buttons
                    .add(
                        new SmallButton(
                            item.getId(),
                            this.width / 2 - 155 + position % 2 * 160,
                            this.height / 6 + 24 * (position >> 1),
                            item,
                            this.options.getMessage(item)
                        )
                    );
            } else {
                this.buttons
                    .add(
                        new SlideButton(
                            item.getId(),
                            this.width / 2 - 155 + position % 2 * 160,
                            this.height / 6 + 24 * (position >> 1),
                            item,
                            this.options.getMessage(item),
                            this.options.getProgressValue(item)
                        )
                    );
            }

            position++;
        }

        this.buttons.add(new Button(200, this.width / 2 - 100, this.height / 6 + 168, language.getElement("gui.done")));
    }

    protected void buttonClicked(Button button) {
        if (button.active) {
            if (button.id < 100 && button instanceof SmallButton) {
                this.options.toggle(((SmallButton)button).getOption(), 1);
                button.msg = this.options.getMessage(Options.Option.getItem(button.id));
            }

            if (button.id == 200) {
                this.minecraft.options.save();
                this.minecraft.setScreen(this.lastScreen);
            }

            ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.minecraft.options, this.minecraft.width, this.minecraft.height);
            int width = ssc.getWidth();
            int height = ssc.getHeight();
            this.init(this.minecraft, width, height);
        }
    }

    public void render(int xm, int ym, float a) {
        this.renderBackground();
        this.drawCenteredString(this.font, this.title, this.width / 2, 20, 16777215);
        super.render(xm, ym, a);
    }
}
