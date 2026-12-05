package net.minecraft.client.renderer.entity;

import java.util.Random;
import net.minecraft.client.gui.Font;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class ItemRenderer extends EntityRenderer<ItemEntity> {
    private TileRenderer tileRenderer = new TileRenderer();
    private Random random = new Random();
    public boolean useColor = true;

    public ItemRenderer() {
    }

    public void render(ItemEntity itemEntity, double x, double y, double z, float rot, float a) {
        this.random.setSeed(187L);
        ItemInstance item = itemEntity.item;
        RenderSystem.pushMatrix();
        float bob = Mth.sin((itemEntity.age + a) / 10.0F + itemEntity.bobOffs) * 0.1F + 0.1F;
        float spin = ((itemEntity.age + a) / 20.0F + itemEntity.bobOffs) * (180.0F / (float)Math.PI);
        byte count = 1;
        if (itemEntity.item.count > 1) {
            count = 2;
        }

        if (itemEntity.item.count > 5) {
            count = 3;
        }

        if (itemEntity.item.count > 20) {
            count = 4;
        }

        RenderSystem.translate((float)x, (float)y + bob, (float)z);
        if (item.id < 256 && TileRenderer.canRender(Tile.tiles[item.id].getRenderShape())) {
            RenderSystem.rotate(spin, 0.0F, 1.0F, 0.0F);
            this.entityRenderDispatcher.textures.bindBlockAtlas();
            float s = 0.25F;
            if (!Tile.tiles[item.id].isCubeShaped() && item.id != Tile.stoneSlabHalf.id && Tile.tiles[item.id].getRenderShape() != 16) {
                s = 0.5F;
            }

            RenderSystem.scale(s, s, s);

            for (int i = 0; i < count; i++) {
                RenderSystem.pushMatrix();
                if (i > 0) {
                    float xo = (this.random.nextFloat() * 2.0F - 1.0F) * 0.2F / s;
                    float yo = (this.random.nextFloat() * 2.0F - 1.0F) * 0.2F / s;
                    float zo = (this.random.nextFloat() * 2.0F - 1.0F) * 0.2F / s;
                    RenderSystem.translate(xo, yo, zo);
                }

                WorldLight.forEntity(itemEntity, a);
                this.tileRenderer.renderTile(Tile.tiles[item.id], item.getAuxValue());
                RenderSystem.popMatrix();
            }
        } else {
            RenderSystem.scale(0.5F, 0.5F, 0.5F);
            float u0;
            float u1;
            float v0;
            float v1;
            Icon icon = item.getIcon();
            this.entityRenderDispatcher.textures.bindIconAtlas(item.getItem());
            u0 = icon.getU0();
            u1 = icon.getU1();
            v0 = icon.getV0();
            v1 = icon.getV1();

            Tesselator t = Tesselator.instance;
            float r = 1.0F;
            float xo = 0.5F;
            float yo = 0.25F;
            if (this.useColor) {
                int col = Item.items[item.id].getColor(item.getAuxValue());
                float r2 = (col >> 16 & 0xFF) / 255.0F;
                float g = (col >> 8 & 0xFF) / 255.0F;
                float b = (col & 0xFF) / 255.0F;
                RenderSystem.color(r2, g, b, 1.0F);
            }

            WorldLight.forEntity(itemEntity, a);
            WorldLight.setLight(WorldLight.forItem(WorldLight.getLight(), item));

            for (int i = 0; i < count; i++) {
                RenderSystem.pushMatrix();
                if (i > 0) {
                    float _xo = (this.random.nextFloat() * 2.0F - 1.0F) * 0.3F;
                    float _yo = (this.random.nextFloat() * 2.0F - 1.0F) * 0.3F;
                    float _zo = (this.random.nextFloat() * 2.0F - 1.0F) * 0.3F;
                    RenderSystem.translate(_xo, _yo, _zo);
                }

                RenderSystem.rotate(180.0F - this.entityRenderDispatcher.playerRotY, 0.0F, 1.0F, 0.0F);
                t.begin();
                t.normal(0.0F, 1.0F, 0.0F);
                t.vertexUV(0.0F - xo, 0.0F - yo, 0.0, u0, v1);
                t.vertexUV(r - xo, 0.0F - yo, 0.0, u1, v1);
                t.vertexUV(r - xo, 1.0F - yo, 0.0, u1, v0);
                t.vertexUV(0.0F - xo, 1.0F - yo, 0.0, u0, v0);
                t.end();
                RenderSystem.popMatrix();
            }
        }

        RenderSystem.popMatrix();
    }

    /**
     * Draws an item in a GUI slot: as a small block if it is a block that can be drawn that way, otherwise as the
     * flat {@code icon}, which is in whichever atlas {@link Item#hasBlockIcon()} says.
     */
    public void renderGuiItem(Font font, Textures textures, int id, int data, Icon icon, int x, int y) {
        if (id < 256 && TileRenderer.canRender(Tile.tiles[id].getRenderShape())) {
            int paint = id;
            textures.bindBlockAtlas();
            Tile tile = Tile.tiles[paint];
            RenderSystem.pushMatrix();
            RenderSystem.translate(x - 2, y + 3, -3.0F);
            RenderSystem.scale(10.0F, 10.0F, 10.0F);
            RenderSystem.translate(1.0F, 0.5F, 1.0F);
            RenderSystem.scale(1.0F, 1.0F, -1.0F);
            RenderSystem.rotate(210.0F, 1.0F, 0.0F, 0.0F);
            RenderSystem.rotate(45.0F, 0.0F, 1.0F, 0.0F);
            int col = Item.items[id].getColor(data);
            float r = (col >> 16 & 0xFF) / 255.0F;
            float g = (col >> 8 & 0xFF) / 255.0F;
            float b = (col & 0xFF) / 255.0F;
            if (this.useColor) {
                RenderSystem.color(r, g, b, 1.0F);
            }

            RenderSystem.rotate(-90.0F, 0.0F, 1.0F, 0.0F);
            this.tileRenderer.useColor = this.useColor;
            this.tileRenderer.renderTile(tile, data);
            this.tileRenderer.useColor = true;
            RenderSystem.popMatrix();
        } else if (icon != null) {
            RenderSystem.disableLighting();
            textures.bindIconAtlas(Item.items[id]);

            int col = Item.items[id].getColor(data);
            float r = (col >> 16 & 0xFF) / 255.0F;
            float g = (col >> 8 & 0xFF) / 255.0F;
            float b = (col & 0xFF) / 255.0F;
            if (this.useColor) {
                RenderSystem.color(r, g, b, 1.0F);
            }

            this.blitIcon(x, y, icon, 16, 16);

            RenderSystem.enableLighting();
        }

        RenderSystem.enableCull();
    }

    public void renderGuiItem(Font font, Textures textures, ItemInstance item, int x, int y) {
        if (item != null) {
            this.renderGuiItem(font, textures, item.id, item.getAuxValue(), item.getIcon(), x, y);
        }
    }

    public void renderGuiItemDecorations(Font font, Textures textures, ItemInstance item, int x, int y) {
        if (item != null) {
            if (item.count > 1) {
                String amount = "" + item.count;
                RenderSystem.disableLighting();
                RenderSystem.disableDepthTest();
                font.drawShadow(amount, x + 19 - 2 - font.width(amount), y + 6 + 3, 16777215);
                RenderSystem.enableLighting();
                RenderSystem.enableDepthTest();
            }

            if (item.isDamaged()) {
                int p = (int)Math.round(13.0 - item.getDamageValue() * 13.0 / item.getMaxDamage());
                int cc = (int)Math.round(255.0 - item.getDamageValue() * 255.0 / item.getMaxDamage());
                RenderSystem.disableLighting();
                RenderSystem.disableDepthTest();
                RenderSystem.disableTexture();
                Tesselator t = Tesselator.instance;
                int ca = 255 - cc << 16 | cc << 8;
                int cb = (255 - cc) / 4 << 16 | 16128;
                this.fillRect(t, x + 2, y + 13, 13, 2, 0);
                this.fillRect(t, x + 2, y + 13, 12, 1, cb);
                this.fillRect(t, x + 2, y + 13, p, 1, ca);
                RenderSystem.enableTexture();
                RenderSystem.enableLighting();
                RenderSystem.enableDepthTest();
                RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
            }
        }
    }

    private void fillRect(Tesselator t, int x, int y, int w, int h, int c) {
        t.begin();
        t.color(c);
        t.vertex(x + 0, y + 0, 0.0);
        t.vertex(x + 0, y + h, 0.0);
        t.vertex(x + w, y + h, 0.0);
        t.vertex(x + w, y + 0, 0.0);
        t.end();
    }

    /** Draws all of {@code icon}, which must be in the bound texture, as a {@code w} by {@code h} rectangle. */
    public void blitIcon(int x, int y, Icon icon, int w, int h) {
        float blitOffset = 0.0F;
        Tesselator t = Tesselator.instance;
        t.begin();
        t.vertexUV(x + 0, y + h, blitOffset, icon.getU0(), icon.getV1());
        t.vertexUV(x + w, y + h, blitOffset, icon.getU1(), icon.getV1());
        t.vertexUV(x + w, y + 0, blitOffset, icon.getU1(), icon.getV0());
        t.vertexUV(x + 0, y + 0, blitOffset, icon.getU0(), icon.getV0());
        t.end();
    }

    public void blit(int x, int y, int sx, int sy, int w, int h) {
        float blitOffset = 0.0F;
        float us = 0.00390625F;
        float vs = 0.00390625F;
        Tesselator t = Tesselator.instance;
        t.begin();
        t.vertexUV(x + 0, y + h, blitOffset, (sx + 0) * us, (sy + h) * vs);
        t.vertexUV(x + w, y + h, blitOffset, (sx + w) * us, (sy + h) * vs);
        t.vertexUV(x + w, y + 0, blitOffset, (sx + w) * us, (sy + 0) * vs);
        t.vertexUV(x + 0, y + 0, blitOffset, (sx + 0) * us, (sy + 0) * vs);
        t.end();
    }
}
