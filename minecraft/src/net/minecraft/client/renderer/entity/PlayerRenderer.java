package net.minecraft.client.renderer.entity;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ArmorItem;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class PlayerRenderer extends MobRenderer<Player> {
    private HumanoidModel humanoidModel = (HumanoidModel)this.model;
    private HumanoidModel armorParts1 = new HumanoidModel(1.0F);
    private HumanoidModel armorParts2 = new HumanoidModel(0.5F);
    private static final String[] MATERIAL_NAMES = new String[]{"cloth", "chain", "iron", "diamond", "gold"};

    public PlayerRenderer() {
        super(new HumanoidModel(0.0F));
    }

    protected boolean prepareArmor(Player player, int layer, float a) {
        ItemInstance itemInstance = player.inventory.getArmor(3 - layer);
        if (itemInstance != null) {
            Item item = itemInstance.getItem();
            if (item instanceof ArmorItem) {
                ArmorItem armorItem = (ArmorItem)item;
                this.bindTexture("/armor/" + MATERIAL_NAMES[armorItem.renderIndex] + "_" + (layer == 2 ? 2 : 1) + ".png");
                HumanoidModel armor = layer == 2 ? this.armorParts2 : this.armorParts1;
                armor.head.visible = layer == 0;
                armor.hair.visible = layer == 0;
                armor.body.visible = layer == 1 || layer == 2;
                armor.arm0.visible = layer == 1;
                armor.arm1.visible = layer == 1;
                armor.leg0.visible = layer == 2 || layer == 3;
                armor.leg1.visible = layer == 2 || layer == 3;
                this.setArmor(armor);
                return true;
            }
        }

        return false;
    }

    public void render(Player mob, double x, double y, double z, float rot, float a) {
        ItemInstance item = mob.inventory.getSelected();
        this.armorParts1.holdingRightHand = this.armorParts2.holdingRightHand = this.humanoidModel.holdingRightHand = item != null;
        this.armorParts1.sneaking = this.armorParts2.sneaking = this.humanoidModel.sneaking = mob.isSneaking();
        double yp = y - mob.heightOffset;
        if (mob.isSneaking() && !(mob instanceof LocalPlayer)) {
            yp -= 0.125;
        }

        super.render(mob, x, yp, z, rot, a);
        this.armorParts1.sneaking = this.armorParts2.sneaking = this.humanoidModel.sneaking = false;
        this.armorParts1.holdingRightHand = this.armorParts2.holdingRightHand = this.humanoidModel.holdingRightHand = false;
    }

    protected void renderName(Player mob, double x, double y, double z) {
        if (Minecraft.isGuiVisible() && mob != this.entityRenderDispatcher.player) {
            float size = 1.6F;
            float s = 0.016666668F * size;
            float dist = mob.distanceTo(this.entityRenderDispatcher.player);
            float maxDist = mob.isSneaking() ? 32.0F : 64.0F;
            if (dist < maxDist) {
                String name = mob.name;
                if (!mob.isSneaking()) {
                    if (mob.isSleeping()) {
                        this.renderNameTag(mob, name, x, y - 1.5, z, 64);
                    } else {
                        this.renderNameTag(mob, name, x, y, z, 64);
                    }
                } else {
                    Font font = this.getFont();
                    RenderSystem.pushMatrix();
                    RenderSystem.translate((float)x + 0.0F, (float)y + 2.3F, (float)z);
                    RenderSystem.normal(0.0F, 1.0F, 0.0F);
                    RenderSystem.rotate(-this.entityRenderDispatcher.playerRotY, 0.0F, 1.0F, 0.0F);
                    RenderSystem.rotate(this.entityRenderDispatcher.playerRotX, 1.0F, 0.0F, 0.0F);
                    RenderSystem.scale(-s, -s, s);
                    RenderSystem.disableLighting();
                    RenderSystem.translate(0.0F, 0.25F / s, 0.0F);
                    RenderSystem.depthMask(false);
                    RenderSystem.enableBlend();
                    RenderSystem.blendFunc(770, 771);
                    Tesselator t = Tesselator.instance;
                    RenderSystem.disableTexture();
                    t.begin();
                    int w = font.width(name) / 2;
                    t.color(0.0F, 0.0F, 0.0F, 0.25F);
                    t.vertex(-w - 1, -1.0, 0.0);
                    t.vertex(-w - 1, 8.0, 0.0);
                    t.vertex(w + 1, 8.0, 0.0);
                    t.vertex(w + 1, -1.0, 0.0);
                    t.end();
                    RenderSystem.enableTexture();
                    RenderSystem.depthMask(true);
                    font.draw(name, -font.width(name) / 2, 0, 553648127);
                    RenderSystem.enableLighting();
                    RenderSystem.disableBlend();
                    RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
                    RenderSystem.popMatrix();
                }
            }
        }
    }

    protected void additionalRendering(Player mob, float a) {
        ItemInstance headGear = mob.inventory.getArmor(3);
        if (headGear != null && headGear.getItem().id < 256) {
            RenderSystem.pushMatrix();
            this.humanoidModel.head.translateTo(0.0625F);
            if (TileRenderer.canRender(Tile.tiles[headGear.id].getRenderShape())) {
                float s = 0.625F;
                RenderSystem.translate(0.0F, -0.25F, 0.0F);
                RenderSystem.rotate(180.0F, 0.0F, 1.0F, 0.0F);
                RenderSystem.scale(s, -s, s);
            }

            this.entityRenderDispatcher.itemInHandRenderer.renderItem(mob, headGear);
            RenderSystem.popMatrix();
        }

        if (mob.name.equals("deadmau5") && this.bindTexture(mob.customTextureUrl, null)) {
            for (int i = 0; i < 2; i++) {
                float yr = mob.yRotO + (mob.yRot - mob.yRotO) * a - (mob.yBodyRotO + (mob.yBodyRot - mob.yBodyRotO) * a);
                float xr = mob.xRotO + (mob.xRot - mob.xRotO) * a;
                RenderSystem.pushMatrix();
                RenderSystem.rotate(yr, 0.0F, 1.0F, 0.0F);
                RenderSystem.rotate(xr, 1.0F, 0.0F, 0.0F);
                RenderSystem.translate(0.375F * (i * 2 - 1), 0.0F, 0.0F);
                RenderSystem.translate(0.0F, -0.375F, 0.0F);
                RenderSystem.rotate(-xr, 1.0F, 0.0F, 0.0F);
                RenderSystem.rotate(-yr, 0.0F, 1.0F, 0.0F);
                float s = 1.3333334F;
                RenderSystem.scale(s, s, s);
                this.humanoidModel.renderEars(0.0625F);
                RenderSystem.popMatrix();
            }
        }

        if (this.bindTexture(mob.cloakTexture, null)) {
            RenderSystem.pushMatrix();
            RenderSystem.translate(0.0F, 0.0F, 0.125F);
            double xd = mob.xCloakO + (mob.xCloak - mob.xCloakO) * a - (mob.xo + (mob.x - mob.xo) * a);
            double yd = mob.yCloakO + (mob.yCloak - mob.yCloakO) * a - (mob.yo + (mob.y - mob.yo) * a);
            double zd = mob.zCloakO + (mob.zCloak - mob.zCloakO) * a - (mob.zo + (mob.z - mob.zo) * a);
            float yr = mob.yBodyRotO + (mob.yBodyRot - mob.yBodyRotO) * a;
            double xa = Mth.sin(yr * (float) Math.PI / 180.0F);
            double za = -Mth.cos(yr * (float) Math.PI / 180.0F);
            float flap = (float)yd * 10.0F;
            if (flap < -6.0F) {
                flap = -6.0F;
            }

            if (flap > 32.0F) {
                flap = 32.0F;
            }

            float lean = (float)(xd * xa + zd * za) * 100.0F;
            float lean2 = (float)(xd * za - zd * xa) * 100.0F;
            if (lean < 0.0F) {
                lean = 0.0F;
            }

            float pow = mob.oBob + (mob.bob - mob.oBob) * a;
            flap += Mth.sin((mob.walkDistO + (mob.walkDist - mob.walkDistO) * a) * 6.0F) * 32.0F * pow;
            if (mob.isSneaking()) {
                flap += 25.0F;
            }

            RenderSystem.rotate(6.0F + lean / 2.0F + flap, 1.0F, 0.0F, 0.0F);
            RenderSystem.rotate(lean2 / 2.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.rotate(-lean2 / 2.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(180.0F, 0.0F, 1.0F, 0.0F);
            this.humanoidModel.renderCloak(0.0625F);
            RenderSystem.popMatrix();
        }

        ItemInstance item = mob.inventory.getSelected();
        if (item != null) {
            RenderSystem.pushMatrix();
            this.humanoidModel.arm0.translateTo(0.0625F);
            RenderSystem.translate(-0.0625F, 0.4375F, 0.0625F);
            if (mob.fishing != null) {
                item = new ItemInstance(Item.stick);
            }

            if (item.id < 256 && TileRenderer.canRender(Tile.tiles[item.id].getRenderShape())) {
                float s = 0.5F;
                RenderSystem.translate(0.0F, 0.1875F, -0.3125F);
                s *= 0.75F;
                RenderSystem.rotate(20.0F, 1.0F, 0.0F, 0.0F);
                RenderSystem.rotate(45.0F, 0.0F, 1.0F, 0.0F);
                RenderSystem.scale(s, -s, s);
            } else if (Item.items[item.id].isHandEquipped()) {
                float s = 0.625F;
                if (Item.items[item.id].isMirroredArt()) {
                    RenderSystem.rotate(180.0F, 0.0F, 0.0F, 1.0F);
                    RenderSystem.translate(0.0F, -0.125F, 0.0F);
                }

                RenderSystem.translate(0.0F, 0.1875F, 0.0F);
                RenderSystem.scale(s, -s, s);
                RenderSystem.rotate(-100.0F, 1.0F, 0.0F, 0.0F);
                RenderSystem.rotate(45.0F, 0.0F, 1.0F, 0.0F);
            } else {
                float s = 0.375F;
                RenderSystem.translate(0.25F, 0.1875F, -0.1875F);
                RenderSystem.scale(s, s, s);
                RenderSystem.rotate(60.0F, 0.0F, 0.0F, 1.0F);
                RenderSystem.rotate(-90.0F, 1.0F, 0.0F, 0.0F);
                RenderSystem.rotate(20.0F, 0.0F, 0.0F, 1.0F);
            }

            this.entityRenderDispatcher.itemInHandRenderer.renderItem(mob, item);
            RenderSystem.popMatrix();
        }
    }

    protected void scale(Player player, float a) {
        float s = 0.9375F;
        RenderSystem.scale(s, s, s);
    }

    public void renderHand() {
        this.humanoidModel.attackTime = 0.0F;
        this.humanoidModel.setupAnim(0.0F, 0.0F, 0.0F, 0.0F, 0.0F, 0.0625F);
        this.humanoidModel.arm0.render(0.0625F);
    }

    protected void setupPosition(Player mob, double x, double y, double z) {
        if (mob.isAlive() && mob.isSleeping()) {
            super.setupPosition(mob, x + mob.bedOffsetX, y + mob.bedOffsetY, z + mob.bedOffsetZ);
        } else {
            super.setupPosition(mob, x, y, z);
        }
    }

    protected void setupRotations(Player mob, float bob, float bodyRot, float a) {
        if (mob.isAlive() && mob.isSleeping()) {
            RenderSystem.rotate(mob.getSleepRotation(), 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(this.getFlipDegrees(mob), 0.0F, 0.0F, 1.0F);
            RenderSystem.rotate(270.0F, 0.0F, 1.0F, 0.0F);
        } else {
            super.setupRotations(mob, bob, bodyRot, a);
        }
    }
}
