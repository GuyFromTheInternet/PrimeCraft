package net.minecraft.client.renderer;

import java.nio.Buffer;
import java.nio.FloatBuffer;
import java.util.List;
import java.util.Random;
import net.minecraft.client.Lighting;
import net.minecraft.client.MemoryTracker;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gamemode.CreativeMode;
import net.minecraft.client.gui.ScreenSizeCalculator;
import net.minecraft.client.particle.ParticleEngine;
import net.minecraft.client.particle.SmokeParticle;
import net.minecraft.client.particle.WaterDropParticle;
import net.minecraft.client.renderer.culling.Frustum;
import net.minecraft.client.renderer.culling.FrustumCuller;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.chunk.ChunkCache;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import org.lwjgl.input.Mouse;
import org.lwjgl.opengl.GL11;
import org.lwjgl.opengl.GLContext;
import org.lwjgl.util.glu.GLU;
import util.Mth;
import util.SmoothFloat;

public class GameRenderer {
    public static boolean anaglyph3d = false;
    public static int anaglyphEye;
    private Minecraft mc;
    private float renderDistance = 0.0F;
    public ItemInHandRenderer itemInHandRenderer;
    private int tick;
    private Entity hovered = null;
    private SmoothFloat smoothTurnX = new SmoothFloat();
    private SmoothFloat smoothTurnY = new SmoothFloat();
    private SmoothFloat smoothDistance = new SmoothFloat();
    private SmoothFloat smoothRotation = new SmoothFloat();
    private SmoothFloat smoothTilt = new SmoothFloat();
    private SmoothFloat smoothRoll = new SmoothFloat();
    private float thirdDistance = 4.0F;
    private float thirdDistanceO = 4.0F;
    private float thirdRotation = 0.0F;
    private float thirdRotationO = 0.0F;
    private float thirdTilt = 0.0F;
    private float thirdTiltO = 0.0F;
    private float fovOffset = 0.0F;
    private float fovOffsetO = 0.0F;
    private float cameraRoll = 0.0F;
    private float cameraRollO = 0.0F;
    private boolean cameraIsInCloud = false;
    private double zoom = 1.0;
    private double zoom_x = 0.0;
    private double zoom_y = 0.0;
    private long lastActiveTime = System.currentTimeMillis();
    private long lastFrameTime = 0L;
    private Random random = new Random();
    private int rainSoundTicks = 0;
    volatile int volatile1 = 0;
    volatile int volatile2 = 0;
    FloatBuffer lb = MemoryTracker.createFloatBuffer(16);
    float fr;
    float fg;
    float fb;
    private float fogBrO;
    private float fogBr;
    /** When positive, the vertical field of view in degrees, replacing the default 70 and its water and death effects. */
    public float fovOverride = 0.0F;

    public GameRenderer(Minecraft mc) {
        this.mc = mc;
        this.itemInHandRenderer = new ItemInHandRenderer(mc);
    }

    public void tick() {
        this.fogBrO = this.fogBr;
        this.thirdDistanceO = this.thirdDistance;
        this.thirdRotationO = this.thirdRotation;
        this.thirdTiltO = this.thirdTilt;
        this.fovOffsetO = this.fovOffset;
        this.cameraRollO = this.cameraRoll;
        if (this.mc.cameraTargetPlayer == null) {
            this.mc.cameraTargetPlayer = this.mc.player;
        }

        this.fogBr = this.fogBr + (this.getFogBrightnessTarget() - this.fogBr) * 0.1F;
        // Rain falls with the world: while the test harness holds the world still, the drops hang where they are.
        boolean worldMoving = this.mc.harness == null || !this.mc.harness.isWorldFrozen();
        if (worldMoving) {
            this.tick++;
        }

        this.itemInHandRenderer.tick();
        if (worldMoving) {
            this.tickRain();
        }
    }

    /** The fog brightness the view eases towards: the light where the camera is, lifted at short render distances. */
    private float getFogBrightnessTarget() {
        float brr = this.mc
            .level
            .getBrightness(Mth.floor(this.mc.cameraTargetPlayer.x), Mth.floor(this.mc.cameraTargetPlayer.y), Mth.floor(this.mc.cameraTargetPlayer.z));
        float whiteness = (3 - this.mc.options.viewDistance) / 3.0F;
        return brr * (1.0F - whiteness) + whiteness;
    }

    /**
     * Skips the view's easing to where it is heading: the fog to the brightness around the camera, the screen-edge
     * vignette to the player's light and the held item fully raised, as after standing still for a while. Used for
     * repeatable screenshots.
     */
    public void settleView() {
        if (this.mc.level != null && this.mc.cameraTargetPlayer != null) {
            this.fogBr = this.fogBrO = this.getFogBrightnessTarget();
        }

        if (this.mc.player != null) {
            this.itemInHandRenderer.settle();
            this.mc.gui.settleVignette();
        }
    }

    /**
     * The block whose crack shows how far digging has got: the one being dug. In the game that is always the block the
     * player looks at; the test harness can dig any block.
     */
    private HitResult getCrackTarget() {
        HitResult digging = this.mc.harness != null ? this.mc.harness.getMiningTarget() : null;
        return digging != null ? digging : this.mc.hitResult;
    }

    public void pick(float a) {
        if (this.mc.cameraTargetPlayer != null) {
            if (this.mc.level != null) {
                double range = this.mc.gameMode.getPickRange();
                this.mc.hitResult = this.mc.cameraTargetPlayer.pick(range, a);
                double dist = range;
                Vec3 from = this.mc.cameraTargetPlayer.getPos(a);
                if (this.mc.hitResult != null) {
                    dist = this.mc.hitResult.pos.distanceTo(from);
                }

                if (this.mc.gameMode instanceof CreativeMode) {
                    range = 32.0;
                    dist = 32.0;
                } else {
                    if (dist > 3.0) {
                        dist = 3.0;
                    }

                    range = dist;
                }

                Vec3 pv = this.mc.cameraTargetPlayer.getViewVector(a);
                Vec3 to = from.add(pv.x * range, pv.y * range, pv.z * range);
                this.hovered = null;
                float g = 1.0F;
                List objects = this.mc
                    .level
                    .getEntities(this.mc.cameraTargetPlayer, this.mc.cameraTargetPlayer.bb.expand(pv.x * range, pv.y * range, pv.z * range).grow(g, g, g));
                double nearest = 0.0;

                for (int i = 0; i < objects.size(); i++) {
                    Entity e = (Entity)objects.get(i);
                    if (e.isPickable()) {
                        float rr = e.getPickRadius();
                        AABB bb = e.bb.grow(rr, rr, rr);
                        HitResult p = bb.clip(from, to);
                        if (bb.contains(from)) {
                            if (0.0 < nearest || nearest == 0.0) {
                                this.hovered = e;
                                nearest = 0.0;
                            }
                        } else if (p != null) {
                            double dd = from.distanceTo(p.pos);
                            if (dd < nearest || nearest == 0.0) {
                                this.hovered = e;
                                nearest = dd;
                            }
                        }
                    }
                }

                if (this.hovered != null && !(this.mc.gameMode instanceof CreativeMode)) {
                    this.mc.hitResult = new HitResult(this.hovered);
                }
            }
        }
    }

    private float getFov(float a) {
        if (this.fovOverride > 0.0F) {
            return this.fovOverride;
        }

        Mob player = this.mc.cameraTargetPlayer;
        float fov = 70.0F;
        if (player.isUnderLiquid(Material.water)) {
            fov = 60.0F;
        }

        if (player.health <= 0) {
            float duration = player.deathTime + a;
            fov /= (1.0F - 500.0F / (duration + 500.0F)) * 2.0F + 1.0F;
        }

        return fov + this.fovOffsetO + (this.fovOffset - this.fovOffsetO) * a;
    }

    private void bobHurt(float a) {
        Mob player = this.mc.cameraTargetPlayer;
        float hurt = player.hurtTime - a;
        if (player.health <= 0) {
            float duration = player.deathTime + a;
            GL11.glRotatef(40.0F - 8000.0F / (duration + 200.0F), 0.0F, 0.0F, 1.0F);
        }

        if (!(hurt < 0.0F)) {
            hurt /= player.hurtDuration;
            hurt = Mth.sin(hurt * hurt * hurt * hurt * (float) Math.PI);
            float rr = player.hurtDir;
            GL11.glRotatef(-rr, 0.0F, 1.0F, 0.0F);
            GL11.glRotatef(-hurt * 14.0F, 0.0F, 0.0F, 1.0F);
            GL11.glRotatef(rr, 0.0F, 1.0F, 0.0F);
        }
    }

    private void bobView(float a) {
        if (this.mc.cameraTargetPlayer instanceof Player) {
            Player player = (Player)this.mc.cameraTargetPlayer;
            float wda = player.walkDist - player.walkDistO;
            float b = -(player.walkDist + wda * a);
            float bob = player.oBob + (player.bob - player.oBob) * a;
            float tilt = player.oTilt + (player.tilt - player.oTilt) * a;
            GL11.glTranslatef(Mth.sin(b * (float) Math.PI) * bob * 0.5F, -Math.abs(Mth.cos(b * (float) Math.PI) * bob), 0.0F);
            GL11.glRotatef(Mth.sin(b * (float) Math.PI) * bob * 3.0F, 0.0F, 0.0F, 1.0F);
            GL11.glRotatef(Math.abs(Mth.cos(b * (float) Math.PI - 0.2F) * bob) * 5.0F, 1.0F, 0.0F, 0.0F);
            GL11.glRotatef(tilt, 1.0F, 0.0F, 0.0F);
        }
    }

    private void moveCameraToPlayer(float a) {
        Mob player = this.mc.cameraTargetPlayer;
        float heightOffset = player.heightOffset - 1.62F;
        double x = player.xo + (player.x - player.xo) * a;
        double y = player.yo + (player.y - player.yo) * a - heightOffset;
        double z = player.zo + (player.z - player.zo) * a;
        GL11.glRotatef(this.cameraRollO + (this.cameraRoll - this.cameraRollO) * a, 0.0F, 0.0F, 1.0F);
        if (player.isSleeping()) {
            heightOffset = (float)(heightOffset + 1.0);
            GL11.glTranslatef(0.0F, 0.3F, 0.0F);
            if (!this.mc.options.fixedCamera) {
                int t = this.mc.level.getTile(Mth.floor(player.x), Mth.floor(player.y), Mth.floor(player.z));
                if (t == Tile.bed.id) {
                    int data = this.mc.level.getData(Mth.floor(player.x), Mth.floor(player.y), Mth.floor(player.z));
                    int direction = data & 3;
                    GL11.glRotatef(direction * 90, 0.0F, 1.0F, 0.0F);
                }

                GL11.glRotatef(player.yRotO + (player.yRot - player.yRotO) * a + 180.0F, 0.0F, -1.0F, 0.0F);
                GL11.glRotatef(player.xRotO + (player.xRot - player.xRotO) * a, -1.0F, 0.0F, 0.0F);
            }
        } else if (this.mc.options.thirdPersonView) {
            double cameraDist = this.thirdDistanceO + (this.thirdDistance - this.thirdDistanceO) * a;
            if (this.mc.options.fixedCamera) {
                float rotationY = this.thirdRotationO + (this.thirdRotation - this.thirdRotationO) * a;
                float tilt = this.thirdTiltO + (this.thirdTilt - this.thirdTiltO) * a;
                GL11.glTranslatef(0.0F, 0.0F, (float)(-cameraDist));
                GL11.glRotatef(tilt, 1.0F, 0.0F, 0.0F);
                GL11.glRotatef(rotationY, 0.0F, 1.0F, 0.0F);
            } else {
                float yRot = player.yRot;
                float xRot = player.xRot;
                double xd = -Mth.sin(yRot / 180.0F * (float) Math.PI) * Mth.cos(xRot / 180.0F * (float) Math.PI) * cameraDist;
                double zd = Mth.cos(yRot / 180.0F * (float) Math.PI) * Mth.cos(xRot / 180.0F * (float) Math.PI) * cameraDist;
                double yd = -Mth.sin(xRot / 180.0F * (float) Math.PI) * cameraDist;

                for (int i = 0; i < 8; i++) {
                    float xo = (i & 1) * 2 - 1;
                    float yo = (i >> 1 & 1) * 2 - 1;
                    float zo = (i >> 2 & 1) * 2 - 1;
                    xo *= 0.1F;
                    yo *= 0.1F;
                    zo *= 0.1F;
                    HitResult hr = this.mc.level.clip(Vec3.newTemp(x + xo, y + yo, z + zo), Vec3.newTemp(x - xd + xo + zo, y - yd + yo, z - zd + zo));
                    if (hr != null) {
                        double dist = hr.pos.distanceTo(Vec3.newTemp(x, y, z));
                        if (dist < cameraDist) {
                            cameraDist = dist;
                        }
                    }
                }

                GL11.glRotatef(player.xRot - xRot, 1.0F, 0.0F, 0.0F);
                GL11.glRotatef(player.yRot - yRot, 0.0F, 1.0F, 0.0F);
                GL11.glTranslatef(0.0F, 0.0F, (float)(-cameraDist));
                GL11.glRotatef(yRot - player.yRot, 0.0F, 1.0F, 0.0F);
                GL11.glRotatef(xRot - player.xRot, 1.0F, 0.0F, 0.0F);
            }
        } else {
            GL11.glTranslatef(0.0F, 0.0F, -0.1F);
        }

        if (!this.mc.options.fixedCamera) {
            GL11.glRotatef(player.xRotO + (player.xRot - player.xRotO) * a, 1.0F, 0.0F, 0.0F);
            GL11.glRotatef(player.yRotO + (player.yRot - player.yRotO) * a + 180.0F, 0.0F, 1.0F, 0.0F);
        }

        GL11.glTranslatef(0.0F, heightOffset, 0.0F);
        x = player.xo + (player.x - player.xo) * a;
        y = player.yo + (player.y - player.yo) * a - heightOffset;
        z = player.zo + (player.z - player.zo) * a;
        this.cameraIsInCloud = this.mc.levelRenderer.isCloudAt(x, y, z, a);
    }

    private void setupCamera(float a, int eye) {
        this.renderDistance = 256 >> this.mc.options.viewDistance;
        GL11.glMatrixMode(5889);
        GL11.glLoadIdentity();
        float stereoScale = 0.07F;
        if (this.mc.options.anaglyph3d) {
            GL11.glTranslatef(-(eye * 2 - 1) * stereoScale, 0.0F, 0.0F);
        }

        if (this.zoom != 1.0) {
            GL11.glTranslatef((float)this.zoom_x, (float)(-this.zoom_y), 0.0F);
            GL11.glScaled(this.zoom, this.zoom, 1.0);
            GLU.gluPerspective(this.getFov(a), (float)this.mc.width / this.mc.height, 0.05F, this.renderDistance * 2.0F);
        } else {
            GLU.gluPerspective(this.getFov(a), (float)this.mc.width / this.mc.height, 0.05F, this.renderDistance * 2.0F);
        }

        GL11.glMatrixMode(5888);
        GL11.glLoadIdentity();
        if (this.mc.options.anaglyph3d) {
            GL11.glTranslatef((eye * 2 - 1) * 0.1F, 0.0F, 0.0F);
        }

        this.bobHurt(a);
        if (this.mc.options.bobView) {
            this.bobView(a);
        }

        float pt = this.mc.player.oPortalTime + (this.mc.player.portalTime - this.mc.player.oPortalTime) * a;
        if (pt > 0.0F && this.mc.cameraTargetPlayer == this.mc.player) {
            float ss = 5.0F / (pt * pt + 5.0F) - pt * 0.04F;
            ss *= ss;
            GL11.glRotatef((this.tick + a) * 20.0F, 0.0F, 1.0F, 1.0F);
            GL11.glScalef(1.0F / ss, 1.0F, 1.0F);
            GL11.glRotatef(-(this.tick + a) * 20.0F, 0.0F, 1.0F, 1.0F);
        }

        this.moveCameraToPlayer(a);
    }

    private void renderItemInHand(float a, int eye) {
        GL11.glLoadIdentity();
        if (this.mc.options.anaglyph3d) {
            GL11.glTranslatef((eye * 2 - 1) * 0.1F, 0.0F, 0.0F);
        }

        GL11.glPushMatrix();
        this.bobHurt(a);
        if (this.mc.options.bobView) {
            this.bobView(a);
        }

        // The hand and the screen overlays belong to the player, so they only show while looking through the player's eyes.
        boolean viewingAsPlayer = this.mc.cameraTargetPlayer == this.mc.player;
        if (viewingAsPlayer && !this.mc.options.thirdPersonView && !this.mc.cameraTargetPlayer.isSleeping() && !this.mc.options.hideGui) {
            this.itemInHandRenderer.render(a);
        }

        GL11.glPopMatrix();
        if (viewingAsPlayer && !this.mc.options.thirdPersonView && !this.mc.cameraTargetPlayer.isSleeping()) {
            this.itemInHandRenderer.renderScreenEffect(a);
            this.bobHurt(a);
        }

        if (this.mc.options.bobView) {
            this.bobView(a);
        }
    }

    public void render(float a) {
        if (!this.mc.isWindowActive()) {
            if (System.currentTimeMillis() - this.lastActiveTime > 500L) {
                this.mc.pauseGame();
            }
        } else {
            this.lastActiveTime = System.currentTimeMillis();
        }

        if (this.mc.mouseGrabbed) {
            this.mc.mouseHandler.poll();
            float ss = this.mc.options.sensitivity * 0.6F + 0.2F;
            float sens = ss * ss * ss * 8.0F;
            float xo = this.mc.mouseHandler.xd * sens;
            float yo = this.mc.mouseHandler.yd * sens;
            byte yAxis = 1;
            if (this.mc.options.invertYMouse) {
                yAxis = -1;
            }

            if (this.mc.options.smoothCamera) {
                xo = this.smoothTurnX.getNewDeltaValue(xo, 0.05F * sens);
                yo = this.smoothTurnY.getNewDeltaValue(yo, 0.05F * sens);
            }

            this.mc.player.turn(xo, yo * yAxis);
        }

        if (!this.mc.noRender) {
            anaglyph3d = this.mc.options.anaglyph3d;
            ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.mc.options, this.mc.width, this.mc.height);
            int width = ssc.getWidth();
            int height = ssc.getHeight();
            int xMouse = Mouse.getX() * width / this.mc.width;
            int yMouse = height - Mouse.getY() * height / this.mc.height - 1;
            if (this.mc.harness != null && this.mc.harness.mouseOverride) {
                xMouse = this.mc.harness.mouseX;
                yMouse = this.mc.harness.mouseY;
            }
            short maxFps = 200;
            if (this.mc.options.fpsLimit == 1) {
                maxFps = 120;
            }

            if (this.mc.options.fpsLimit == 2) {
                maxFps = 40;
            }

            if (this.mc.level != null) {
                if (this.mc.options.fpsLimit == 0) {
                    this.renderLevel(a, 0L);
                } else {
                    this.renderLevel(a, this.lastFrameTime + 1000000000 / maxFps);
                }

                if (this.mc.options.fpsLimit == 2) {
                    long sleepTime = (this.lastFrameTime + 1000000000 / maxFps - System.nanoTime()) / 1000000L;
                    if (sleepTime > 0L && sleepTime < 500L) {
                        try {
                            Thread.sleep(sleepTime);
                        } catch (InterruptedException e) {
                            e.printStackTrace();
                        }
                    }
                }

                this.lastFrameTime = System.nanoTime();
                if (!this.mc.options.hideGui || this.mc.screen != null) {
                    this.mc.gui.render(a, this.mc.screen != null, xMouse, yMouse);
                }
            } else {
                GL11.glViewport(0, 0, this.mc.width, this.mc.height);
                GL11.glMatrixMode(5889);
                GL11.glLoadIdentity();
                GL11.glMatrixMode(5888);
                GL11.glLoadIdentity();
                this.setupGuiScreen();
                if (this.mc.options.fpsLimit == 2) {
                    long sleepTime = (this.lastFrameTime + 1000000000 / maxFps - System.nanoTime()) / 1000000L;
                    if (sleepTime < 0L) {
                        sleepTime += 10L;
                    }

                    if (sleepTime > 0L && sleepTime < 500L) {
                        try {
                            Thread.sleep(sleepTime);
                        } catch (InterruptedException e) {
                            e.printStackTrace();
                        }
                    }
                }

                this.lastFrameTime = System.nanoTime();
            }

            if (this.mc.screen != null) {
                GL11.glClear(256);
                this.mc.screen.render(xMouse, yMouse, a);
                if (this.mc.screen != null && this.mc.screen.particles != null) {
                    this.mc.screen.particles.render(a);
                }
            }
        }
    }

    public void renderLevel(float a, long until) {
        GL11.glEnable(2884);
        GL11.glEnable(2929);
        if (this.mc.cameraTargetPlayer == null) {
            this.mc.cameraTargetPlayer = this.mc.player;
        }

        this.pick(a);
        Mob cameraEntity = this.mc.cameraTargetPlayer;
        LevelRenderer levelRenderer = this.mc.levelRenderer;
        ParticleEngine particleEngine = this.mc.particleEngine;
        double xOff = cameraEntity.xOld + (cameraEntity.x - cameraEntity.xOld) * a;
        double yOff = cameraEntity.yOld + (cameraEntity.y - cameraEntity.yOld) * a;
        double zOff = cameraEntity.zOld + (cameraEntity.z - cameraEntity.zOld) * a;
        ChunkSource parent = this.mc.level.getChunkSource();
        if (parent instanceof ChunkCache) {
            ChunkCache chunkCache = (ChunkCache)parent;
            int xt = Mth.floor((int)xOff) >> 4;
            int zt = Mth.floor((int)zOff) >> 4;
            chunkCache.centerOn(xt, zt);
        }

        for (int i = 0; i < 2; i++) {
            if (this.mc.options.anaglyph3d) {
                anaglyphEye = i;
                if (anaglyphEye == 0) {
                    GL11.glColorMask(false, true, true, false);
                } else {
                    GL11.glColorMask(true, false, false, false);
                }
            }

            GL11.glViewport(0, 0, this.mc.width, this.mc.height);
            this.setupClearColor(a);
            GL11.glClear(16640);
            GL11.glEnable(2884);
            this.setupCamera(a, i);
            Frustum.getFrustum();
            if (this.mc.options.viewDistance < 2) {
                this.setupFog(-1, a);
                levelRenderer.renderSky(a);
            }

            GL11.glEnable(2912);
            this.setupFog(1, a);
            if (this.mc.options.ambientOcclusion) {
                GL11.glShadeModel(7425);
            }

            FrustumCuller frustum = new FrustumCuller();
            frustum.prepare(xOff, yOff, zOff);
            this.mc.levelRenderer.cull(frustum, a);
            if (i == 0) {
                while (!this.mc.levelRenderer.updateDirtyChunks(cameraEntity, false) && until != 0L) {
                    long diff = until - System.nanoTime();
                    if (diff < 0L || diff > 1000000000L) {
                        break;
                    }
                }
            }

            this.setupFog(0, a);
            GL11.glEnable(2912);
            this.mc.textures.bindBlockAtlas();
            Lighting.turnOff();
            levelRenderer.render(cameraEntity, 0, a);
            GL11.glShadeModel(7424);
            Lighting.turnOn();
            levelRenderer.renderEntities(cameraEntity.getPos(a), frustum, a);
            particleEngine.renderLit(cameraEntity, a);
            Lighting.turnOff();
            this.setupFog(0, a);
            particleEngine.render(cameraEntity, a);
            if (this.mc.hitResult != null && cameraEntity.isUnderLiquid(Material.water) && cameraEntity instanceof Player) {
                Player player = (Player)cameraEntity;
                GL11.glDisable(3008);
                levelRenderer.renderHit(player, this.getCrackTarget(), 0, player.inventory.getSelected(), a);
                levelRenderer.renderHitOutline(player, this.mc.hitResult, 0, player.inventory.getSelected(), a);
                GL11.glEnable(3008);
            }

            GL11.glBlendFunc(770, 771);
            this.setupFog(0, a);
            GL11.glEnable(3042);
            GL11.glDisable(2884);
            this.mc.textures.bindBlockAtlas();
            if (this.mc.options.fancyGraphics) {
                if (this.mc.options.ambientOcclusion) {
                    GL11.glShadeModel(7425);
                }

                GL11.glColorMask(false, false, false, false);
                int visible = levelRenderer.render(cameraEntity, 1, a);
                if (this.mc.options.anaglyph3d) {
                    if (anaglyphEye == 0) {
                        GL11.glColorMask(false, true, true, true);
                    } else {
                        GL11.glColorMask(true, false, false, true);
                    }
                } else {
                    GL11.glColorMask(true, true, true, true);
                }

                if (visible > 0) {
                    levelRenderer.renderSameAsLast(1, a);
                }

                GL11.glShadeModel(7424);
            } else {
                levelRenderer.render(cameraEntity, 1, a);
            }

            GL11.glDepthMask(true);
            GL11.glEnable(2884);
            GL11.glDisable(3042);
            if (this.zoom == 1.0 && cameraEntity instanceof Player && this.mc.hitResult != null && !cameraEntity.isUnderLiquid(Material.water)) {
                Player player = (Player)cameraEntity;
                GL11.glDisable(3008);
                levelRenderer.renderHit(player, this.getCrackTarget(), 0, player.inventory.getSelected(), a);
                levelRenderer.renderHitOutline(player, this.mc.hitResult, 0, player.inventory.getSelected(), a);
                GL11.glEnable(3008);
            } else if (this.zoom == 1.0 && this.mc.harness != null && this.mc.harness.isMining() && !cameraEntity.isUnderLiquid(Material.water)) {
                // The test harness can dig a block while the player looks elsewhere, and shows it from its free camera:
                // the crack is drawn on it all the same (the outline still only marks what the player looks at).
                GL11.glDisable(3008);
                levelRenderer.renderHit(cameraEntity, this.mc.harness.getMiningTarget(), 0, null, a);
                GL11.glEnable(3008);
            }

            this.renderWeather(a);
            GL11.glDisable(2912);
            if (this.hovered != null) {
            }

            this.setupFog(0, a);
            GL11.glEnable(2912);
            levelRenderer.renderClouds(a);
            GL11.glDisable(2912);
            this.setupFog(1, a);
            if (this.zoom == 1.0) {
                GL11.glClear(256);
                this.renderItemInHand(a, i);
            }

            if (!this.mc.options.anaglyph3d) {
                return;
            }
        }

        GL11.glColorMask(true, true, true, false);
    }

    private void tickRain() {
        float rainLevel = this.mc.level.getRainLevel(1.0F);
        if (!this.mc.options.fancyGraphics) {
            rainLevel /= 2.0F;
        }

        if (rainLevel != 0.0F) {
            this.random.setSeed(this.tick * 312987231L);
            Mob mob = this.mc.cameraTargetPlayer;
            Level level = this.mc.level;
            int x0 = Mth.floor(mob.x);
            int y0 = Mth.floor(mob.y);
            int z0 = Mth.floor(mob.z);
            byte r = 10;
            double x = 0.0;
            double y = 0.0;
            double z = 0.0;
            int count = 0;

            for (int i = 0; i < (int)(100.0F * rainLevel * rainLevel); i++) {
                int xt = x0 + this.random.nextInt(r) - this.random.nextInt(r);
                int zt = z0 + this.random.nextInt(r) - this.random.nextInt(r);
                int yt = level.getTopSolidBlock(xt, zt);
                int tile = level.getTile(xt, yt - 1, zt);
                if (yt <= y0 + r && yt >= y0 - r && level.getBiomeSource().getBiome(xt, zt).canRain()) {
                    float xa = this.random.nextFloat();
                    float za = this.random.nextFloat();
                    if (tile > 0) {
                        if (Tile.tiles[tile].material == Material.lava) {
                            this.mc.particleEngine.add(new SmokeParticle(level, xt + xa, yt + 0.1F - Tile.tiles[tile].yy0, zt + za, 0.0, 0.0, 0.0));
                        } else {
                            if (this.random.nextInt(++count) == 0) {
                                x = xt + xa;
                                y = yt + 0.1F - Tile.tiles[tile].yy0;
                                z = zt + za;
                            }

                            this.mc.particleEngine.add(new WaterDropParticle(level, xt + xa, yt + 0.1F - Tile.tiles[tile].yy0, zt + za));
                        }
                    }
                }
            }

            if (count > 0 && this.random.nextInt(3) < this.rainSoundTicks++) {
                this.rainSoundTicks = 0;
                if (y > mob.y + 1.0 && level.getTopSolidBlock(Mth.floor(mob.x), Mth.floor(mob.z)) > Mth.floor(mob.y)) {
                    this.mc.level.playSound(x, y, z, "ambient.weather.rain", 0.1F, 0.5F);
                } else {
                    this.mc.level.playSound(x, y, z, "ambient.weather.rain", 0.2F, 1.0F);
                }
            }
        }
    }

    protected void renderWeather(float a) {
        float rainLevel = this.mc.level.getRainLevel(a);
        if (!(rainLevel <= 0.0F)) {
            Mob mob = this.mc.cameraTargetPlayer;
            Level level = this.mc.level;
            int x0 = Mth.floor(mob.x);
            int y0 = Mth.floor(mob.y);
            int z0 = Mth.floor(mob.z);
            Tesselator t = Tesselator.instance;
            GL11.glDisable(2884);
            GL11.glNormal3f(0.0F, 1.0F, 0.0F);
            GL11.glEnable(3042);
            GL11.glBlendFunc(770, 771);
            GL11.glAlphaFunc(516, 0.01F);
            GL11.glBindTexture(3553, this.mc.textures.loadTexture("/environment/snow.png"));
            double xo = mob.xOld + (mob.x - mob.xOld) * a;
            double yo = mob.yOld + (mob.y - mob.yOld) * a;
            double zo = mob.zOld + (mob.z - mob.zOld) * a;
            int yMin = Mth.floor(yo);
            byte r = 5;
            if (this.mc.options.fancyGraphics) {
                r = 10;
            }

            Biome[] biomeBlock = level.getBiomeSource().getBiomeBlock(x0 - r, z0 - r, r * 2 + 1, r * 2 + 1);
            int p = 0;

            for (int xx = x0 - r; xx <= x0 + r; xx++) {
                for (int zz = z0 - r; zz <= z0 + r; zz++) {
                    Biome biome = biomeBlock[p++];
                    if (biome.isSnowCovered()) {
                        int yTop = level.getTopSolidBlock(xx, zz);
                        if (yTop < 0) {
                            yTop = 0;
                        }

                        int y = yTop;
                        if (y < yMin) {
                            y = yMin;
                        }

                        int yy0 = y0 - r;
                        int yy1 = y0 + r;
                        if (yy0 < yTop) {
                            yy0 = yTop;
                        }

                        if (yy1 < yTop) {
                            yy1 = yTop;
                        }

                        float s = 1.0F;
                        if (yy0 != yy1) {
                            this.random.setSeed(xx * xx * 3121 + xx * 45238971 + zz * zz * 418711 + zz * 13761);
                            float time = this.tick + a;
                            float ra = ((this.tick & 511) + a) / 512.0F;
                            float uo = this.random.nextFloat() + time * 0.01F * (float)this.random.nextGaussian();
                            float vo = this.random.nextFloat() + time * (float)this.random.nextGaussian() * 0.001F;
                            double xd = xx + 0.5F - mob.x;
                            double zd = zz + 0.5F - mob.z;
                            float dd = Mth.sqrt(xd * xd + zd * zd) / r;
                            t.begin();
                            float br = level.getBrightness(xx, y, zz);
                            GL11.glColor4f(br, br, br, ((1.0F - dd * dd) * 0.3F + 0.5F) * rainLevel);
                            t.offset(-xo * 1.0, -yo * 1.0, -zo * 1.0);
                            t.vertexUV(xx + 0, yy0, zz + 0.5, 0.0F * s + uo, yy0 * s / 4.0F + ra * s + vo);
                            t.vertexUV(xx + 1, yy0, zz + 0.5, 1.0F * s + uo, yy0 * s / 4.0F + ra * s + vo);
                            t.vertexUV(xx + 1, yy1, zz + 0.5, 1.0F * s + uo, yy1 * s / 4.0F + ra * s + vo);
                            t.vertexUV(xx + 0, yy1, zz + 0.5, 0.0F * s + uo, yy1 * s / 4.0F + ra * s + vo);
                            t.vertexUV(xx + 0.5, yy0, zz + 0, 0.0F * s + uo, yy0 * s / 4.0F + ra * s + vo);
                            t.vertexUV(xx + 0.5, yy0, zz + 1, 1.0F * s + uo, yy0 * s / 4.0F + ra * s + vo);
                            t.vertexUV(xx + 0.5, yy1, zz + 1, 1.0F * s + uo, yy1 * s / 4.0F + ra * s + vo);
                            t.vertexUV(xx + 0.5, yy1, zz + 0, 0.0F * s + uo, yy1 * s / 4.0F + ra * s + vo);
                            t.offset(0.0, 0.0, 0.0);
                            t.end();
                        }
                    }
                }
            }

            GL11.glBindTexture(3553, this.mc.textures.loadTexture("/environment/rain.png"));
            if (this.mc.options.fancyGraphics) {
                r = 10;
            }

            p = 0;

            for (int xx = x0 - r; xx <= x0 + r; xx++) {
                for (int zz = z0 - r; zz <= z0 + r; zz++) {
                    Biome biome = biomeBlock[p++];
                    if (biome.canRain()) {
                        int yTop = level.getTopSolidBlock(xx, zz);
                        int y = y0 - r;
                        int yy1 = y0 + r;
                        if (y < yTop) {
                            y = yTop;
                        }

                        if (yy1 < yTop) {
                            yy1 = yTop;
                        }

                        float s = 1.0F;
                        if (y != yy1) {
                            this.random.setSeed(xx * xx * 3121 + xx * 45238971 + zz * zz * 418711 + zz * 13761);
                            float ra = ((this.tick + xx * xx * 3121 + xx * 45238971 + zz * zz * 418711 + zz * 13761 & 31) + a)
                                / 32.0F
                                * (3.0F + this.random.nextFloat());
                            double xd = xx + 0.5F - mob.x;
                            double zd = zz + 0.5F - mob.z;
                            float dd = Mth.sqrt(xd * xd + zd * zd) / r;
                            t.begin();
                            float br = level.getBrightness(xx, 128, zz) * 0.85F + 0.15F;
                            GL11.glColor4f(br, br, br, ((1.0F - dd * dd) * 0.5F + 0.5F) * rainLevel);
                            t.offset(-xo * 1.0, -yo * 1.0, -zo * 1.0);
                            t.vertexUV(xx + 0, y, zz + 0.5, 0.0F * s, y * s / 4.0F + ra * s);
                            t.vertexUV(xx + 1, y, zz + 0.5, 1.0F * s, y * s / 4.0F + ra * s);
                            t.vertexUV(xx + 1, yy1, zz + 0.5, 1.0F * s, yy1 * s / 4.0F + ra * s);
                            t.vertexUV(xx + 0, yy1, zz + 0.5, 0.0F * s, yy1 * s / 4.0F + ra * s);
                            t.vertexUV(xx + 0.5, y, zz + 0, 0.0F * s, y * s / 4.0F + ra * s);
                            t.vertexUV(xx + 0.5, y, zz + 1, 1.0F * s, y * s / 4.0F + ra * s);
                            t.vertexUV(xx + 0.5, yy1, zz + 1, 1.0F * s, yy1 * s / 4.0F + ra * s);
                            t.vertexUV(xx + 0.5, yy1, zz + 0, 0.0F * s, yy1 * s / 4.0F + ra * s);
                            t.offset(0.0, 0.0, 0.0);
                            t.end();
                        }
                    }
                }
            }

            GL11.glEnable(2884);
            GL11.glDisable(3042);
            GL11.glAlphaFunc(516, 0.1F);
        }
    }

    public void setupGuiScreen() {
        ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.mc.options, this.mc.width, this.mc.height);
        GL11.glClear(256);
        GL11.glMatrixMode(5889);
        GL11.glLoadIdentity();
        GL11.glOrtho(0.0, ssc.exactWidth, ssc.exactHeight, 0.0, 1000.0, 3000.0);
        GL11.glMatrixMode(5888);
        GL11.glLoadIdentity();
        GL11.glTranslatef(0.0F, 0.0F, -2000.0F);
    }

    private void setupClearColor(float a) {
        Level level = this.mc.level;
        Mob player = this.mc.cameraTargetPlayer;
        float whiteness = 1.0F / (4 - this.mc.options.viewDistance);
        whiteness = 1.0F - (float)Math.pow(whiteness, 0.25);
        Vec3 skyColor = level.getSkyColor(this.mc.cameraTargetPlayer, a);
        float sr = (float)skyColor.x;
        float sg = (float)skyColor.y;
        float sb = (float)skyColor.z;
        Vec3 fogColor = level.getFogColor(a);
        this.fr = (float)fogColor.x;
        this.fg = (float)fogColor.y;
        this.fb = (float)fogColor.z;
        this.fr = this.fr + (sr - this.fr) * whiteness;
        this.fg = this.fg + (sg - this.fg) * whiteness;
        this.fb = this.fb + (sb - this.fb) * whiteness;
        float rainLevel = level.getRainLevel(a);
        if (rainLevel > 0.0F) {
            float rr = 1.0F - rainLevel * 0.5F;
            float bb = 1.0F - rainLevel * 0.4F;
            this.fr *= rr;
            this.fg *= rr;
            this.fb *= bb;
        }

        float thunderLevel = level.getThunderLevel(a);
        if (thunderLevel > 0.0F) {
            float ss = 1.0F - thunderLevel * 0.5F;
            this.fr *= ss;
            this.fg *= ss;
            this.fb *= ss;
        }

        if (this.cameraIsInCloud) {
            Vec3 cc = level.getCloudColor(a);
            this.fr = (float)cc.x;
            this.fg = (float)cc.y;
            this.fb = (float)cc.z;
        } else if (player.isUnderLiquid(Material.water)) {
            this.fr = 0.02F;
            this.fg = 0.02F;
            this.fb = 0.2F;
        } else if (player.isUnderLiquid(Material.lava)) {
            this.fr = 0.6F;
            this.fg = 0.1F;
            this.fb = 0.0F;
        }

        float brr = this.fogBrO + (this.fogBr - this.fogBrO) * a;
        this.fr *= brr;
        this.fg *= brr;
        this.fb *= brr;
        if (this.mc.options.anaglyph3d) {
            float frr = (this.fr * 30.0F + this.fg * 59.0F + this.fb * 11.0F) / 100.0F;
            float fgg = (this.fr * 30.0F + this.fg * 70.0F) / 100.0F;
            float fbb = (this.fr * 30.0F + this.fb * 70.0F) / 100.0F;
            this.fr = frr;
            this.fg = fgg;
            this.fb = fbb;
        }

        GL11.glClearColor(this.fr, this.fg, this.fb, 0.0F);
    }

    private void setupFog(int i, float a) {
        Mob player = this.mc.cameraTargetPlayer;
        GL11.glFog(2918, this.getBuffer(this.fr, this.fg, this.fb, 1.0F));
        GL11.glNormal3f(0.0F, -1.0F, 0.0F);
        GL11.glColor4f(1.0F, 1.0F, 1.0F, 1.0F);
        if (this.cameraIsInCloud) {
            GL11.glFogi(2917, 2048);
            GL11.glFogf(2914, 0.1F);
            float r = 1.0F;
            float g = 1.0F;
            float b = 1.0F;
            if (this.mc.options.anaglyph3d) {
                float rr = (r * 30.0F + g * 59.0F + b * 11.0F) / 100.0F;
                float gg = (r * 30.0F + g * 70.0F) / 100.0F;
                float bb = (r * 30.0F + b * 70.0F) / 100.0F;
            }
        } else if (player.isUnderLiquid(Material.water)) {
            GL11.glFogi(2917, 2048);
            GL11.glFogf(2914, 0.1F);
            float r = 0.4F;
            float g = 0.4F;
            float b = 0.9F;
            if (this.mc.options.anaglyph3d) {
                float rr = (r * 30.0F + g * 59.0F + b * 11.0F) / 100.0F;
                float gg = (r * 30.0F + g * 70.0F) / 100.0F;
                float bb = (r * 30.0F + b * 70.0F) / 100.0F;
            }
        } else if (player.isUnderLiquid(Material.lava)) {
            GL11.glFogi(2917, 2048);
            GL11.glFogf(2914, 2.0F);
            float r = 0.4F;
            float g = 0.3F;
            float b = 0.3F;
            if (this.mc.options.anaglyph3d) {
                float rr = (r * 30.0F + g * 59.0F + b * 11.0F) / 100.0F;
                float gg = (r * 30.0F + g * 70.0F) / 100.0F;
                float bb = (r * 30.0F + b * 70.0F) / 100.0F;
            }
        } else {
            GL11.glFogi(2917, 9729);
            GL11.glFogf(2915, this.renderDistance * 0.25F);
            GL11.glFogf(2916, this.renderDistance);
            if (i < 0) {
                GL11.glFogf(2915, 0.0F);
                GL11.glFogf(2916, this.renderDistance * 0.8F);
            }

            if (GLContext.getCapabilities().GL_NV_fog_distance) {
                GL11.glFogi(34138, 34139);
            }

            if (this.mc.level.dimension.foggy) {
                GL11.glFogf(2915, 0.0F);
            }
        }

        GL11.glEnable(2903);
        GL11.glColorMaterial(1028, 4608);
    }

    private FloatBuffer getBuffer(float a, float b, float c, float d) {
        ((Buffer)this.lb).clear();
        this.lb.put(a).put(b).put(c).put(d);
        ((Buffer)this.lb).flip();
        return this.lb;
    }
}
