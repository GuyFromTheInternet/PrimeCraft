package net.minecraft.client.gui;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import net.minecraft.client.Options;
import net.minecraft.client.locale.Language;

/** Options > Language: one button per language in {@code /lang/languages.txt}; the current one is greyed out. */
public class LanguageSelectScreen extends Screen {
    private final Screen lastScreen;
    private final Options options;
    private final List<String> codes = new ArrayList<>();
    private String title;
    private String warning;

    public LanguageSelectScreen(Screen lastScreen, Options options) {
        this.lastScreen = lastScreen;
        this.options = options;
    }

    public void init() {
        Language language = Language.getInstance();
        this.title = language.getElement("options.languageTitle");
        this.warning = language.getElement("options.languageWarning");
        this.codes.clear();
        int i = 0;

        for (Map.Entry<String, String> entry : language.getLanguages().entrySet()) {
            Button button = new Button(i, this.width / 2 - 100, this.height / 6 + 24 * i, entry.getValue());
            button.active = !entry.getKey().equals(language.getLanguage());
            this.buttons.add(button);
            this.codes.add(entry.getKey());
            i++;
        }

        this.buttons.add(new Button(200, this.width / 2 - 100, this.height / 6 + 168, language.getElement("gui.done")));
    }

    protected void buttonClicked(Button button) {
        if (!button.active) {
            return;
        }

        if (button.id == 200) {
            this.minecraft.setScreen(this.lastScreen);
        } else if (button.id < this.codes.size()) {
            Language.getInstance().setLanguage(this.codes.get(button.id));
            this.options.language = Language.getInstance().getLanguage();
            this.options.save();
            // Build the screen again, so that its own text is in the new language too.
            this.minecraft.setScreen(new LanguageSelectScreen(this.lastScreen, this.options));
        }
    }

    public void render(int xm, int ym, float a) {
        this.renderBackground();
        this.drawCenteredString(this.font, this.title, this.width / 2, 20, 16777215);
        this.drawCenteredString(this.font, "(" + this.warning + ")", this.width / 2, this.height / 6 + 148, 8421504);
        super.render(xm, ym, a);
    }
}
