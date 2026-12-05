package net.minecraft.client.renderer;

import net.minecraft.client.Lighting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.entity.EntityRenderDispatcher;
import net.minecraft.client.renderer.entity.EntityRenderer;
import net.minecraft.client.renderer.entity.PlayerRenderer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.storage.MapSavedData;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class ItemInHandRenderer {
    private Minecraft mc;
    private ItemInstance selectedItem = null;
    private float height = 0.0F;
    private float oHeight = 0.0F;
    private TileRenderer tileRenderer = new TileRenderer();
    private MapDrawer mapDrawer;
    private int lastSlot = -1;

    public ItemInHandRenderer(Minecraft mc) {
        this.mc = mc;
        this.mapDrawer = new MapDrawer(mc.font, mc.options, mc.textures);
    }

    public void renderItem(Mob player, ItemInstance item) {
        RenderSystem.pushMatrix();
        if (item.id < 256 && TileRenderer.canRender(Tile.tiles[item.id].getRenderShape())) {
            this.mc.textures.bindBlockAtlas();
            WorldLight.forEntity(player, 1.0F);
            this.tileRenderer.renderTile(Tile.tiles[item.id], item.getAuxValue());
        } else {
            float u0;
            float u1;
            float v0;
            float v1;
            int slicesX;
            int slicesY;
            Icon icon = player.getItemInHandIcon(item);
            this.mc.textures.bindIconAtlas(item.getItem());
            int light = WorldLight.getLight();
            if (WorldLight.isOn()) {
                WorldLight.setLight(WorldLight.forItem(light, item));
            }

            u1 = icon.getU(0.0);
            u0 = icon.getU(15.99F);
            v0 = icon.getV(0.0);
            v1 = icon.getV(15.99F);
            slicesX = icon.getWidth();
            slicesY = icon.getHeight();

            Tesselator t = Tesselator.instance;
            // The sprite is given depth by one thin quad per column and per row of its pixels, each textured with
            // the middle of its column or row.
            float halfTexelU = (u0 - u1) / (slicesX * 2);
            float halfTexelV = (v1 - v0) / (slicesY * 2);
            float r = 1.0F;
            float xo = 0.0F;
            float yo = 0.3F;
            RenderSystem.translate(-xo, -yo, 0.0F);
            float s = 1.5F;
            RenderSystem.scale(s, s, s);
            RenderSystem.rotate(50.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(335.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.translate(-0.9375F, -0.0625F, 0.0F);
            float dd = 0.0625F;
            t.begin();
            t.normal(0.0F, 0.0F, 1.0F);
            t.vertexUV(0.0, 0.0, 0.0, u0, v1);
            t.vertexUV(r, 0.0, 0.0, u1, v1);
            t.vertexUV(r, 1.0, 0.0, u1, v0);
            t.vertexUV(0.0, 1.0, 0.0, u0, v0);
            t.end();
            t.begin();
            t.normal(0.0F, 0.0F, -1.0F);
            t.vertexUV(0.0, 1.0, 0.0F - dd, u0, v0);
            t.vertexUV(r, 1.0, 0.0F - dd, u1, v0);
            t.vertexUV(r, 0.0, 0.0F - dd, u1, v1);
            t.vertexUV(0.0, 0.0, 0.0F - dd, u0, v1);
            t.end();
            t.begin();
            t.normal(-1.0F, 0.0F, 0.0F);

            for (int i = 0; i < slicesX; i++) {
                float p = (float)i / slicesX;
                float uu = u0 + (u1 - u0) * p - halfTexelU;
                float xx = r * p;
                t.vertexUV(xx, 0.0, 0.0F - dd, uu, v1);
                t.vertexUV(xx, 0.0, 0.0, uu, v1);
                t.vertexUV(xx, 1.0, 0.0, uu, v0);
                t.vertexUV(xx, 1.0, 0.0F - dd, uu, v0);
            }

            t.end();
            t.begin();
            t.normal(1.0F, 0.0F, 0.0F);

            for (int i = 0; i < slicesX; i++) {
                float p = (float)i / slicesX;
                float uu = u0 + (u1 - u0) * p - halfTexelU;
                float xx = r * p + 1.0F / slicesX;
                t.vertexUV(xx, 1.0, 0.0F - dd, uu, v0);
                t.vertexUV(xx, 1.0, 0.0, uu, v0);
                t.vertexUV(xx, 0.0, 0.0, uu, v1);
                t.vertexUV(xx, 0.0, 0.0F - dd, uu, v1);
            }

            t.end();
            t.begin();
            t.normal(0.0F, 1.0F, 0.0F);

            for (int i = 0; i < slicesY; i++) {
                float p = (float)i / slicesY;
                float vv = v1 + (v0 - v1) * p - halfTexelV;
                float yy = r * p + 1.0F / slicesY;
                t.vertexUV(0.0, yy, 0.0, u0, vv);
                t.vertexUV(r, yy, 0.0, u1, vv);
                t.vertexUV(r, yy, 0.0F - dd, u1, vv);
                t.vertexUV(0.0, yy, 0.0F - dd, u0, vv);
            }

            t.end();
            t.begin();
            t.normal(0.0F, -1.0F, 0.0F);

            for (int i = 0; i < slicesY; i++) {
                float p = (float)i / slicesY;
                float vv = v1 + (v0 - v1) * p - halfTexelV;
                float yy = r * p;
                t.vertexUV(r, yy, 0.0, u1, vv);
                t.vertexUV(0.0, yy, 0.0, u0, vv);
                t.vertexUV(0.0, yy, 0.0F - dd, u0, vv);
                t.vertexUV(r, yy, 0.0F - dd, u1, vv);
            }

            t.end();
            WorldLight.setLight(light);
        }

        RenderSystem.popMatrix();
    }

    public void render(float a) {
        float h = this.oHeight + (this.height - this.oHeight) * a;
        LocalPlayer player = this.mc.player;
        float xr = player.xRotO + (player.xRot - player.xRotO) * a;
        RenderSystem.pushMatrix();
        RenderSystem.rotate(xr, 1.0F, 0.0F, 0.0F);
        RenderSystem.rotate(player.yRotO + (player.yRot - player.yRotO) * a, 0.0F, 1.0F, 0.0F);
        Lighting.turnOn();
        RenderSystem.popMatrix();
        ItemInstance item = this.selectedItem;
        int light = this.mc.level.getLightColor(Mth.floor(player.x), Mth.floor(player.y), Mth.floor(player.z), 0);
        WorldLight.setLight(light);
        if (item != null) {
            int col = Item.items[item.id].getColor(item.getAuxValue());
            float r = (col >> 16 & 0xFF) / 255.0F;
            float g = (col >> 8 & 0xFF) / 255.0F;
            float b = (col & 0xFF) / 255.0F;
            RenderSystem.color(r, g, b, 1.0F);
        } else {
            RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        }

        if (item != null && item.id == Item.map.id) {
            RenderSystem.pushMatrix();
            float d = 0.8F;
            float swing = player.getAttackAnim(a);
            float swing1 = Mth.sin(swing * (float) Math.PI);
            float swing2 = Mth.sin(Mth.sqrt(swing) * (float) Math.PI);
            RenderSystem.translate(-swing2 * 0.4F, Mth.sin(Mth.sqrt(swing) * (float) Math.PI * 2.0F) * 0.2F, -swing1 * 0.2F);
            swing = 1.0F - xr / 45.0F + 0.1F;
            if (swing < 0.0F) {
                swing = 0.0F;
            }

            if (swing > 1.0F) {
                swing = 1.0F;
            }

            swing = -Mth.cos(swing * (float) Math.PI) * 0.5F + 0.5F;
            RenderSystem.translate(0.0F, 0.0F * d - (1.0F - h) * 1.2F - swing * 0.5F + 0.04F, -0.9F * d);
            RenderSystem.rotate(90.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(swing * -85.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.bindTexture(this.mc.textures.loadHttpTexture(this.mc.player.customTextureUrl, this.mc.player.getTexture()));

            for (int i = 0; i < 2; i++) {
                int dir = i * 2 - 1;
                RenderSystem.pushMatrix();
                RenderSystem.translate(-0.0F, -0.6F, 1.1F * dir);
                RenderSystem.rotate(-45 * dir, 1.0F, 0.0F, 0.0F);
                RenderSystem.rotate(-90.0F, 0.0F, 0.0F, 1.0F);
                RenderSystem.rotate(59.0F, 0.0F, 0.0F, 1.0F);
                RenderSystem.rotate(-65 * dir, 0.0F, 1.0F, 0.0F);
                EntityRenderer renderer = EntityRenderDispatcher.instance.getRenderer(this.mc.player);
                PlayerRenderer playerRenderer = (PlayerRenderer)renderer;
                float s = 1.0F;
                RenderSystem.scale(s, s, s);
                playerRenderer.renderHand();
                RenderSystem.popMatrix();
            }

            swing1 = player.getAttackAnim(a);
            swing2 = Mth.sin(swing1 * swing1 * (float) Math.PI);
            float swing3 = Mth.sin(Mth.sqrt(swing1) * (float) Math.PI);
            RenderSystem.rotate(-swing2 * 20.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(-swing3 * 20.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.rotate(-swing3 * 80.0F, 1.0F, 0.0F, 0.0F);
            swing1 = 0.38F;
            RenderSystem.scale(swing1, swing1, swing1);
            RenderSystem.rotate(90.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(180.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.translate(-1.0F, -1.0F, 0.0F);
            swing2 = 0.015625F;
            RenderSystem.scale(swing2, swing2, swing2);
            this.mc.textures.bind(this.mc.textures.loadTexture("/misc/mapbg.png"));
            Tesselator t = Tesselator.instance;
            RenderSystem.normal(0.0F, 0.0F, -1.0F);
            t.begin();
            byte vo = 7;
            t.vertexUV(0 - vo, 128 + vo, 0.0, 0.0, 1.0);
            t.vertexUV(128 + vo, 128 + vo, 0.0, 1.0, 1.0);
            t.vertexUV(128 + vo, 0 - vo, 0.0, 1.0, 0.0);
            t.vertexUV(0 - vo, 0 - vo, 0.0, 0.0, 0.0);
            t.end();
            MapSavedData mapData = Item.map.getSavedData(item, this.mc.level);
            this.mapDrawer.render(this.mc.player, this.mc.textures, mapData);
            RenderSystem.popMatrix();
        } else if (item != null) {
            RenderSystem.pushMatrix();
            float d = 0.8F;
            float swing = player.getAttackAnim(a);
            float swing1 = Mth.sin(swing * (float) Math.PI);
            float swing2 = Mth.sin(Mth.sqrt(swing) * (float) Math.PI);
            RenderSystem.translate(-swing2 * 0.4F, Mth.sin(Mth.sqrt(swing) * (float) Math.PI * 2.0F) * 0.2F, -swing1 * 0.2F);
            RenderSystem.translate(0.7F * d, -0.65F * d - (1.0F - h) * 0.6F, -0.9F * d);
            RenderSystem.rotate(45.0F, 0.0F, 1.0F, 0.0F);
            swing = player.getAttackAnim(a);
            swing1 = Mth.sin(swing * swing * (float) Math.PI);
            swing2 = Mth.sin(Mth.sqrt(swing) * (float) Math.PI);
            RenderSystem.rotate(-swing1 * 20.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(-swing2 * 20.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.rotate(-swing2 * 80.0F, 1.0F, 0.0F, 0.0F);
            swing = 0.4F;
            RenderSystem.scale(swing, swing, swing);
            if (item.getItem().isMirroredArt()) {
                RenderSystem.rotate(180.0F, 0.0F, 1.0F, 0.0F);
            }

            this.renderItem(player, item);
            RenderSystem.popMatrix();
        } else {
            RenderSystem.pushMatrix();
            float d = 0.8F;
            float swing = player.getAttackAnim(a);
            float swing1 = Mth.sin(swing * (float) Math.PI);
            float swing2 = Mth.sin(Mth.sqrt(swing) * (float) Math.PI);
            RenderSystem.translate(-swing2 * 0.3F, Mth.sin(Mth.sqrt(swing) * (float) Math.PI * 2.0F) * 0.4F, -swing1 * 0.4F);
            RenderSystem.translate(0.8F * d, -0.75F * d - (1.0F - h) * 0.6F, -0.9F * d);
            RenderSystem.rotate(45.0F, 0.0F, 1.0F, 0.0F);
            swing = player.getAttackAnim(a);
            swing1 = Mth.sin(swing * swing * (float) Math.PI);
            swing2 = Mth.sin(Mth.sqrt(swing) * (float) Math.PI);
            RenderSystem.rotate(swing2 * 70.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(-swing1 * 20.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.bindTexture(this.mc.textures.loadHttpTexture(this.mc.player.customTextureUrl, this.mc.player.getTexture()));
            RenderSystem.translate(-1.0F, 3.6F, 3.5F);
            RenderSystem.rotate(120.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.rotate(200.0F, 1.0F, 0.0F, 0.0F);
            RenderSystem.rotate(-135.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.scale(1.0F, 1.0F, 1.0F);
            RenderSystem.translate(5.6F, 0.0F, 0.0F);
            EntityRenderer er = EntityRenderDispatcher.instance.getRenderer(this.mc.player);
            PlayerRenderer playerRenderer = (PlayerRenderer)er;
            swing2 = 1.0F;
            RenderSystem.scale(swing2, swing2, swing2);
            playerRenderer.renderHand();
            RenderSystem.popMatrix();
        }

        Lighting.turnOff();
    }

    public void renderScreenEffect(float a) {
        RenderSystem.disableAlphaTest();
        if (this.mc.player.isOnFire()) {
            this.mc.textures.bindBlockAtlas();
            this.renderFire(a);
        }

        if (this.mc.player.isInWall()) {
            int x = Mth.floor(this.mc.player.x);
            int y = Mth.floor(this.mc.player.y);
            int z = Mth.floor(this.mc.player.z);
            this.mc.textures.bindBlockAtlas();
            int tile = this.mc.level.getTile(x, y, z);
            if (this.mc.level.isSolidTile(x, y, z)) {
                this.renderTex(a, Tile.tiles[tile].getTexture(2));
            } else {
                for (int i = 0; i < 8; i++) {
                    float xo = ((i >> 0) % 2 - 0.5F) * this.mc.player.bbWidth * 0.9F;
                    float yo = ((i >> 1) % 2 - 0.5F) * this.mc.player.bbHeight * 0.2F;
                    float zo = ((i >> 2) % 2 - 0.5F) * this.mc.player.bbWidth * 0.9F;
                    int xt = Mth.floor(x + xo);
                    int yt = Mth.floor(y + yo);
                    int zt = Mth.floor(z + zo);
                    if (this.mc.level.isSolidTile(xt, yt, zt)) {
                        tile = this.mc.level.getTile(xt, yt, zt);
                    }
                }
            }

            if (Tile.tiles[tile] != null) {
                this.renderTex(a, Tile.tiles[tile].getTexture(2));
            }
        }

        if (this.mc.player.isUnderLiquid(Material.water)) {
            int id = this.mc.textures.loadTexture("/misc/water.png");
            RenderSystem.bindTexture(id);
            this.renderWater(a);
        }

        RenderSystem.enableAlphaTest();
    }

    private void renderTex(float a, Icon tex) {
        Tesselator t = Tesselator.instance;
        // The block the head is stuck in, seen from inside: dark whatever the light.
        float br = 0.1F;
        RenderSystem.color(br, br, br, 0.5F);
        RenderSystem.pushMatrix();
        float x0 = -1.0F;
        float x1 = 1.0F;
        float y0 = -1.0F;
        float y1 = 1.0F;
        float z0 = -0.5F;
        float u0 = tex.getU(0.0);
        float u1 = tex.getU(15.99F);
        float v0 = tex.getV(0.0);
        float v1 = tex.getV(15.99F);
        t.begin();
        t.vertexUV(x0, y0, z0, u1, v1);
        t.vertexUV(x1, y0, z0, u0, v1);
        t.vertexUV(x1, y1, z0, u0, v0);
        t.vertexUV(x0, y1, z0, u1, v0);
        t.end();
        RenderSystem.popMatrix();
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
    }

    private void renderWater(float a) {
        Tesselator t = Tesselator.instance;
        // Tinted by the colour of the light the player is in.
        float[] c = WorldLight.colorOf(this.mc.player.getLightColor(a));
        RenderSystem.color(c[0], c[1], c[2], 0.5F);

        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 771);
        RenderSystem.pushMatrix();
        float size = 4.0F;
        float x0 = -1.0F;
        float x1 = 1.0F;
        float y0 = -1.0F;
        float y1 = 1.0F;
        float z0 = -0.5F;
        float uo = -this.mc.player.yRot / 64.0F;
        float vo = this.mc.player.xRot / 64.0F;
        t.begin();
        t.vertexUV(x0, y0, z0, size + uo, size + vo);
        t.vertexUV(x1, y0, z0, 0.0F + uo, size + vo);
        t.vertexUV(x1, y1, z0, 0.0F + uo, 0.0F + vo);
        t.vertexUV(x0, y1, z0, size + uo, 0.0F + vo);
        t.end();
        RenderSystem.popMatrix();
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        RenderSystem.disableBlend();
    }

    private void renderFire(float a) {
        Tesselator t = Tesselator.instance;
        RenderSystem.color(1.0F, 1.0F, 1.0F, 0.9F);
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 771);
        float size = 1.0F;

        for (int i = 0; i < 2; i++) {
            RenderSystem.pushMatrix();
            Icon tex = Tile.fire.getLayerIcon(i);
            float u0 = tex.getU(0.0);
            float u1 = tex.getU(15.99F);
            float v0 = tex.getV(0.0);
            float v1 = tex.getV(15.99F);
            float x0 = (0.0F - size) / 2.0F;
            float x1 = x0 + size;
            float y0 = 0.0F - size / 2.0F;
            float y1 = y0 + size;
            float z0 = -0.5F;
            RenderSystem.translate(-(i * 2 - 1) * 0.24F, -0.3F, 0.0F);
            RenderSystem.rotate((i * 2 - 1) * 10.0F, 0.0F, 1.0F, 0.0F);
            t.begin();
            t.vertexUV(x0, y0, z0, u1, v1);
            t.vertexUV(x1, y0, z0, u0, v1);
            t.vertexUV(x1, y1, z0, u0, v0);
            t.vertexUV(x0, y1, z0, u1, v0);
            t.end();
            RenderSystem.popMatrix();
        }

        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        RenderSystem.disableBlend();
    }

    public void tick() {
        this.oHeight = this.height;
        LocalPlayer player = this.mc.player;
        ItemInstance selected = player.inventory.getSelected();
        ItemInstance nextTile = selected;
        boolean matches = this.lastSlot == player.inventory.selected && nextTile == this.selectedItem;
        if (this.selectedItem == null && nextTile == null) {
            matches = true;
        }

        if (nextTile != null
            && this.selectedItem != null
            && nextTile != this.selectedItem
            && nextTile.id == this.selectedItem.id
            && nextTile.getAuxValue() == this.selectedItem.getAuxValue()) {
            this.selectedItem = nextTile;
            matches = true;
        }

        float max = 0.4F;
        float tHeight = matches ? 1.0F : 0.0F;
        float dd = tHeight - this.height;
        if (dd < -max) {
            dd = -max;
        }

        if (dd > max) {
            dd = max;
        }

        this.height += dd;
        if (this.height < 0.1F) {
            this.selectedItem = nextTile;
            this.lastSlot = player.inventory.selected;
        }
    }

    public void itemPlaced() {
        this.height = 0.0F;
    }

    /** Shows the selected item fully raised at once, skipping the swap animation. */
    public void settle() {
        LocalPlayer player = this.mc.player;
        this.selectedItem = player.inventory.getSelected();
        this.lastSlot = player.inventory.selected;
        this.height = this.oHeight = 1.0F;
    }

    public void itemUsed() {
        this.height = 0.0F;
    }
}
