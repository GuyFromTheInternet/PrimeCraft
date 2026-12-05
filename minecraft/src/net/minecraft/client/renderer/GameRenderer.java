package net.minecraft.client.renderer;

import java.util.List;
import java.util.Random;
import net.minecraft.client.Lighting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gamemode.CreativeMode;
import net.minecraft.client.gui.ScreenSizeCalculator;
import net.minecraft.client.particle.ParticleEngine;
import net.minecraft.client.particle.SmokeParticle;
import net.minecraft.client.particle.WaterDropParticle;
import net.minecraft.client.platform.Mouse;
import net.minecraft.client.renderer.culling.Frustum;
import net.minecraft.client.renderer.culling.FrustumCuller;
import net.minecraft.client.renderer.gpu.FrameProfiler;
import net.minecraft.client.renderer.gpu.FrameUniforms;
import net.minecraft.client.renderer.gpu.Matrix4f;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.gpu.SceneTarget;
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
    float fr;
    float fg;
    float fb;
    /** The fog's colour looking ahead this frame, before any change for 3D anaglyph. */
    final float[] fogColor = new float[3];
    /** The camera's view turned back into the world: see the frame uniforms. */
    private final Matrix4f viewInverse = new Matrix4f();
    /** The world is drawn into this, then laid onto the screen with its bloom before the interface goes over it. */
    private final SceneTarget scene = new SceneTarget();
    /** When positive, the vertical field of view in degrees, replacing the default 70 and its water and death effects. */
    public float fovOverride = 0.0F;
    /** The weather, the sky and the light. */
    public final Atmosphere atmosphere;
    /** The falling snow, flake by flake. */
    private final SnowFall snowFall = new SnowFall();
    public final WorldLight worldLight;

    public GameRenderer(Minecraft mc) {
        this.mc = mc;
        this.itemInHandRenderer = new ItemInHandRenderer(mc);
        this.atmosphere = new Atmosphere(mc);
        this.worldLight = new WorldLight(mc);
    }

    public void tick() {
        this.thirdDistanceO = this.thirdDistance;
        this.thirdRotationO = this.thirdRotation;
        this.thirdTiltO = this.thirdTilt;
        this.fovOffsetO = this.fovOffset;
        this.cameraRollO = this.cameraRoll;
        if (this.mc.cameraTargetPlayer == null) {
            this.mc.cameraTargetPlayer = this.mc.player;
        }

        // Rain falls with the world: while the test harness holds the world still, the drops hang where they are.
        boolean worldMoving = this.mc.harness == null || !this.mc.harness.isWorldFrozen();
        if (worldMoving) {
            this.tick++;
        }

        this.itemInHandRenderer.tick();
        // Where the snow falls round the camera is looked at whether the world moves or not: a picture of it held
        // still shows it where it falls.
        if (this.mc.cameraTargetPlayer != null) {
            this.snowFall.tick(this.mc.level, this.mc.cameraTargetPlayer.x, this.mc.cameraTargetPlayer.z);
        }

        if (worldMoving) {
            this.tickRain();
            this.atmosphere.tick();
        } else {
            // A world held still is drawn as if the weather had settled, so pictures repeat.
            this.atmosphere.settle();
        }
    }

    /**
     * Skips the view's easing to where it is heading: the screen-edge vignette to the player's light and the held item
     * fully raised, as after standing still for a while. Used for repeatable screenshots.
     */
    public void settleView() {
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
            RenderSystem.rotate(40.0F - 8000.0F / (duration + 200.0F), 0.0F, 0.0F, 1.0F);
        }

        if (!(hurt < 0.0F)) {
            hurt /= player.hurtDuration;
            hurt = Mth.sin(hurt * hurt * hurt * hurt * (float) Math.PI);
            float rr = player.hurtDir;
            RenderSystem.rotate(-rr, 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(-hurt * 14.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.rotate(rr, 0.0F, 1.0F, 0.0F);
        }
    }

    private void bobView(float a) {
        if (this.mc.cameraTargetPlayer instanceof Player) {
            Player player = (Player)this.mc.cameraTargetPlayer;
            float wda = player.walkDist - player.walkDistO;
            float b = -(player.walkDist + wda * a);
            float bob = player.oBob + (player.bob - player.oBob) * a;
            float tilt = player.oTilt + (player.tilt - player.oTilt) * a;
            RenderSystem.translate(Mth.sin(b * (float) Math.PI) * bob * 0.5F, -Math.abs(Mth.cos(b * (float) Math.PI) * bob), 0.0F);
            RenderSystem.rotate(Mth.sin(b * (float) Math.PI) * bob * 3.0F, 0.0F, 0.0F, 1.0F);
            RenderSystem.rotate(Math.abs(Mth.cos(b * (float) Math.PI - 0.2F) * bob) * 5.0F, 1.0F, 0.0F, 0.0F);
            RenderSystem.rotate(tilt, 1.0F, 0.0F, 0.0F);
        }
    }

    private void moveCameraToPlayer(float a) {
        Mob player = this.mc.cameraTargetPlayer;
        float heightOffset = player.heightOffset - 1.62F;
        double x = player.xo + (player.x - player.xo) * a;
        double y = player.yo + (player.y - player.yo) * a - heightOffset;
        double z = player.zo + (player.z - player.zo) * a;
        RenderSystem.rotate(this.cameraRollO + (this.cameraRoll - this.cameraRollO) * a, 0.0F, 0.0F, 1.0F);
        if (player.isSleeping()) {
            heightOffset = (float)(heightOffset + 1.0);
            RenderSystem.translate(0.0F, 0.3F, 0.0F);
            if (!this.mc.options.fixedCamera) {
                int t = this.mc.level.getTile(Mth.floor(player.x), Mth.floor(player.y), Mth.floor(player.z));
                if (t == Tile.bed.id) {
                    int data = this.mc.level.getData(Mth.floor(player.x), Mth.floor(player.y), Mth.floor(player.z));
                    int direction = data & 3;
                    RenderSystem.rotate(direction * 90, 0.0F, 1.0F, 0.0F);
                }

                RenderSystem.rotate(player.yRotO + (player.yRot - player.yRotO) * a + 180.0F, 0.0F, -1.0F, 0.0F);
                RenderSystem.rotate(player.xRotO + (player.xRot - player.xRotO) * a, -1.0F, 0.0F, 0.0F);
            }
        } else if (this.mc.options.thirdPersonView) {
            double cameraDist = this.thirdDistanceO + (this.thirdDistance - this.thirdDistanceO) * a;
            if (this.mc.options.fixedCamera) {
                float rotationY = this.thirdRotationO + (this.thirdRotation - this.thirdRotationO) * a;
                float tilt = this.thirdTiltO + (this.thirdTilt - this.thirdTiltO) * a;
                RenderSystem.translate(0.0F, 0.0F, (float)(-cameraDist));
                RenderSystem.rotate(tilt, 1.0F, 0.0F, 0.0F);
                RenderSystem.rotate(rotationY, 0.0F, 1.0F, 0.0F);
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

                RenderSystem.rotate(player.xRot - xRot, 1.0F, 0.0F, 0.0F);
                RenderSystem.rotate(player.yRot - yRot, 0.0F, 1.0F, 0.0F);
                RenderSystem.translate(0.0F, 0.0F, (float)(-cameraDist));
                RenderSystem.rotate(yRot - player.yRot, 0.0F, 1.0F, 0.0F);
                RenderSystem.rotate(xRot - player.xRot, 1.0F, 0.0F, 0.0F);
            }
        } else {
            RenderSystem.translate(0.0F, 0.0F, -0.1F);
        }

        if (!this.mc.options.fixedCamera) {
            RenderSystem.rotate(player.xRotO + (player.xRot - player.xRotO) * a, 1.0F, 0.0F, 0.0F);
            RenderSystem.rotate(player.yRotO + (player.yRot - player.yRotO) * a + 180.0F, 0.0F, 1.0F, 0.0F);
        }

        RenderSystem.translate(0.0F, heightOffset, 0.0F);
        x = player.xo + (player.x - player.xo) * a;
        y = player.yo + (player.y - player.yo) * a - heightOffset;
        z = player.zo + (player.z - player.zo) * a;
        this.cameraIsInCloud = this.mc.levelRenderer.isCloudAt(x, y, z, a);
    }

    private void setupCamera(float a, int eye) {
        this.renderDistance = 256 >> this.mc.options.viewDistance;
        RenderSystem.matrixMode(RenderSystem.PROJECTION);
        RenderSystem.loadIdentity();
        float stereoScale = 0.07F;
        if (this.mc.options.anaglyph3d) {
            RenderSystem.translate(-(eye * 2 - 1) * stereoScale, 0.0F, 0.0F);
        }

        if (this.zoom != 1.0) {
            RenderSystem.translate((float)this.zoom_x, (float)(-this.zoom_y), 0.0F);
            RenderSystem.scale(this.zoom, this.zoom, 1.0);
            perspective(this.getFov(a), (float)this.mc.width / this.mc.height, 0.05F, this.renderDistance * 2.0F);
        } else {
            perspective(this.getFov(a), (float)this.mc.width / this.mc.height, 0.05F, this.renderDistance * 2.0F);
        }

        RenderSystem.matrixMode(RenderSystem.MODELVIEW);
        RenderSystem.loadIdentity();
        if (this.mc.options.anaglyph3d) {
            RenderSystem.translate((eye * 2 - 1) * 0.1F, 0.0F, 0.0F);
        }

        this.bobHurt(a);
        if (this.mc.options.bobView) {
            this.bobView(a);
        }

        float pt = this.mc.player.oPortalTime + (this.mc.player.portalTime - this.mc.player.oPortalTime) * a;
        if (pt > 0.0F && this.mc.cameraTargetPlayer == this.mc.player) {
            float ss = 5.0F / (pt * pt + 5.0F) - pt * 0.04F;
            ss *= ss;
            RenderSystem.rotate((this.tick + a) * 20.0F, 0.0F, 1.0F, 1.0F);
            RenderSystem.scale(1.0F / ss, 1.0F, 1.0F);
            RenderSystem.rotate(-(this.tick + a) * 20.0F, 0.0F, 1.0F, 1.0F);
        }

        this.moveCameraToPlayer(a);
    }

    private void renderItemInHand(float a, int eye) {
        RenderSystem.loadIdentity();
        if (this.mc.options.anaglyph3d) {
            RenderSystem.translate((eye * 2 - 1) * 0.1F, 0.0F, 0.0F);
        }

        RenderSystem.pushMatrix();
        this.bobHurt(a);
        if (this.mc.options.bobView) {
            this.bobView(a);
        }

        // The hand and the screen overlays belong to the player, so they only show while looking through the player's eyes.
        boolean viewingAsPlayer = this.mc.cameraTargetPlayer == this.mc.player;
        if (viewingAsPlayer && !this.mc.options.thirdPersonView && !this.mc.cameraTargetPlayer.isSleeping() && !this.mc.options.hideGui) {
            this.worldLight.turnOn();
            // Lit by the light where the player's eyes are: the hand reaches into a wall the player stands against.
            RenderSystem.setLightPoint(0.0F, 0.0F, 0.0F);
            this.itemInHandRenderer.render(a);
            RenderSystem.clearLightPoint();
            this.worldLight.turnOff();
        }

        RenderSystem.popMatrix();
        if (viewingAsPlayer && !this.mc.options.thirdPersonView && !this.mc.cameraTargetPlayer.isSleeping()) {
            this.itemInHandRenderer.renderScreenEffect(a);
            this.bobHurt(a);
        }

        if (this.mc.options.bobView) {
            this.bobView(a);
        }
    }

    /** Multiplies the current matrix by a perspective projection, as gluPerspective did. */
    private static void perspective(float fovY, float aspect, float near, float far) {
        RenderSystem.perspective(fovY, aspect, near, far);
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
            int yMouse = Mouse.getY() * height / this.mc.height;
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
                FrameProfiler.begin(FrameProfiler.GUI);
                if (!this.mc.options.hideGui || this.mc.screen != null) {
                    this.mc.gui.render(a, this.mc.screen != null, xMouse, yMouse);
                }
            } else {
                RenderSystem.viewport(0, 0, this.mc.width, this.mc.height);
                RenderSystem.matrixMode(RenderSystem.PROJECTION);
                RenderSystem.loadIdentity();
                RenderSystem.matrixMode(RenderSystem.MODELVIEW);
                RenderSystem.loadIdentity();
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
                FrameProfiler.begin(FrameProfiler.GUI);
                RenderSystem.clear(256);
                this.mc.screen.render(xMouse, yMouse, a);
                if (this.mc.screen != null && this.mc.screen.particles != null) {
                    this.mc.screen.particles.render(a);
                }
            }

            FrameProfiler.end(FrameProfiler.GUI);
        }
    }

    public void renderLevel(float a, long until) {
        RenderSystem.enableCull();
        RenderSystem.enableDepthTest();
        if (this.mc.cameraTargetPlayer == null) {
            this.mc.cameraTargetPlayer = this.mc.player;
        }

        FrameProfiler.begin(FrameProfiler.PREPARE);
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

        this.atmosphere.prepare(a);
        this.worldLight.update(this.atmosphere);
        this.atmosphere.writeFrame(RenderSystem.frame(), this.worldLight);
        levelRenderer.rebuildUrgentChunks();
        FrameProfiler.begin(FrameProfiler.LIGHT_VOLUME);
        levelRenderer.lightVolume.update(this.mc.level, xOff, yOff, zOff, a);
        FrameProfiler.begin(FrameProfiler.SHADOW);
        levelRenderer.sunShadow.render(levelRenderer, this.atmosphere, !this.mc.level.dimension.hasCeiling, xOff, yOff, zOff, a);
        FrameProfiler.begin(FrameProfiler.SKY);
        this.scene.begin(this.mc.width, this.mc.height);

        for (int i = 0; i < 2; i++) {
            if (this.mc.options.anaglyph3d) {
                anaglyphEye = i;
                if (anaglyphEye == 0) {
                    RenderSystem.colorMask(false, true, true, false);
                } else {
                    RenderSystem.colorMask(true, false, false, false);
                }
            }

            RenderSystem.viewport(0, 0, this.mc.width, this.mc.height);
            this.setupClearColor(a);
            RenderSystem.clear(16640);
            this.scene.clearGlow();
            RenderSystem.enableCull();
            this.setupCamera(a, i);
            this.writeCamera(xOff, yOff, zOff);
            Frustum.getFrustum();
            this.setupFog(-1, a);
            levelRenderer.renderSky(a);

            RenderSystem.enableFog();
            this.setupFog(1, a);
            FrameProfiler.begin(FrameProfiler.CULL);
            FrustumCuller frustum = new FrustumCuller();
            frustum.prepare(xOff, yOff, zOff);
            this.mc.levelRenderer.cull(frustum, a);
            FrameProfiler.begin(FrameProfiler.CHUNK_UPDATE);
            if (i == 0) {
                while (!this.mc.levelRenderer.updateDirtyChunks(cameraEntity, false) && until != 0L) {
                    long diff = until - System.nanoTime();
                    if (diff < 0L || diff > 1000000000L) {
                        break;
                    }
                }
            }

            FrameProfiler.begin(FrameProfiler.TERRAIN);
            this.setupFog(0, a);
            RenderSystem.enableFog();
            this.mc.textures.bindBlockAtlas();
            Lighting.turnOff();
            this.worldLight.turnOn();
            RenderSystem.alphaThreshold(this.mc.textures.blockCutout());
            levelRenderer.render(cameraEntity, 0, a);
            RenderSystem.alphaThreshold(0.1F);
            FrameProfiler.begin(FrameProfiler.ENTITIES);
            // Whatever moves is lit by the light round each of its corners; the world's blocks carry theirs already.
            RenderSystem.setSmoothLight(true);
            Lighting.turnOn();
            levelRenderer.renderEntities(cameraEntity.getPos(a), frustum, a);
            particleEngine.renderLit(cameraEntity, a);
            Lighting.turnOff();
            FrameProfiler.begin(FrameProfiler.PARTICLES);
            this.setupFog(0, a);
            particleEngine.render(cameraEntity, a);
            if (this.mc.hitResult != null && cameraEntity.isUnderLiquid(Material.water) && cameraEntity instanceof Player) {
                Player player = (Player)cameraEntity;
                RenderSystem.disableAlphaTest();
                this.worldLight.turnOff();
                RenderSystem.glowMask(false);
                levelRenderer.renderHit(player, this.getCrackTarget(), 0, player.inventory.getSelected(), a);
                levelRenderer.renderHitOutline(player, this.mc.hitResult, 0, player.inventory.getSelected(), a);
                RenderSystem.glowMask(true);
                this.worldLight.turnOn();
                RenderSystem.enableAlphaTest();
            }

            RenderSystem.setSmoothLight(false);
            FrameProfiler.begin(FrameProfiler.TRANSLUCENT);
            RenderSystem.blendFunc(770, 771);
            this.setupFog(0, a);
            RenderSystem.enableBlend();
            RenderSystem.disableCull();
            this.mc.textures.bindBlockAtlas();
            if (this.mc.options.fancyGraphics) {
                RenderSystem.colorMask(false, false, false, false);
                int visible = levelRenderer.render(cameraEntity, 1, a);
                if (this.mc.options.anaglyph3d) {
                    if (anaglyphEye == 0) {
                        RenderSystem.colorMask(false, true, true, true);
                    } else {
                        RenderSystem.colorMask(true, false, false, true);
                    }
                } else {
                    RenderSystem.colorMask(true, true, true, true);
                }

                if (visible > 0) {
                    levelRenderer.renderSameAsLast(1, a);
                }

            } else {
                levelRenderer.render(cameraEntity, 1, a);
            }

            // The soft particles, the smoke and the dust and the falling leaves that thin away as they go, over the water.
            RenderSystem.setSmoothLight(true);
            particleEngine.renderSoft(cameraEntity, a);
            RenderSystem.setSmoothLight(false);
            FrameProfiler.begin(FrameProfiler.OVERLAY);
            RenderSystem.depthMask(true);
            RenderSystem.enableCull();
            RenderSystem.disableBlend();
            // The crack and the outline are drawn over the world as they are, not lit, and leave the glow under them.
            this.worldLight.turnOff();
            RenderSystem.glowMask(false);
            if (this.zoom == 1.0 && cameraEntity instanceof Player && this.mc.hitResult != null && !cameraEntity.isUnderLiquid(Material.water)) {
                Player player = (Player)cameraEntity;
                RenderSystem.disableAlphaTest();
                levelRenderer.renderHit(player, this.getCrackTarget(), 0, player.inventory.getSelected(), a);
                levelRenderer.renderHitOutline(player, this.mc.hitResult, 0, player.inventory.getSelected(), a);
                RenderSystem.enableAlphaTest();
            } else if (this.zoom == 1.0 && this.mc.harness != null && this.mc.harness.isMining() && !cameraEntity.isUnderLiquid(Material.water)) {
                // The test harness can dig a block while the player looks elsewhere, and shows it from its free camera:
                // the crack is drawn on it all the same (the outline still only marks what the player looks at).
                RenderSystem.disableAlphaTest();
                levelRenderer.renderHit(cameraEntity, this.mc.harness.getMiningTarget(), 0, null, a);
                RenderSystem.enableAlphaTest();
            }

            RenderSystem.glowMask(true);
            RenderSystem.setSmoothLight(true);
            FrameProfiler.begin(FrameProfiler.WEATHER);
            this.renderWeather(a);
            FrameProfiler.begin(FrameProfiler.CLOUDS);
            RenderSystem.disableFog();
            this.setupFog(0, a);
            RenderSystem.enableFog();
            levelRenderer.renderClouds(a);
            RenderSystem.disableFog();
            this.setupFog(1, a);
            FrameProfiler.begin(FrameProfiler.HAND);
            if (this.zoom == 1.0) {
                RenderSystem.clear(256);
                this.renderItemInHand(a, i);
            }

            RenderSystem.setSmoothLight(false);
            FrameProfiler.end(FrameProfiler.HAND);

            if (!this.mc.options.anaglyph3d) {
                break;
            }
        }

        FrameProfiler.begin(FrameProfiler.POST);
        this.scene.finish(this.mc.options.bloom);
        if (this.mc.options.anaglyph3d) {
            RenderSystem.colorMask(true, true, true, false);
        }

        FrameProfiler.end(FrameProfiler.POST);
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

    /**
     * Rain and snow. The snow falls flake by flake (SnowFall), each flake lit by the light where it is and drifting in
     * the wind. The rain falls in columns, each lit by the light where it falls (a torch lights the rain around it,
     * lightning all of it), driven slanting by the wind and its gusts.
     */
    /**
     * How much of a sheet of rain is drawn by how near it comes to the eye: none within 0.4 blocks, all of it from 1.6.
     * The sheet runs from its foot corner along (ux, 0, uz), a block, and up the streak along (vx, vy, vz); (dx, dy, dz)
     * is the eye from that corner. The nearest point is found by turns along each edge, as the sheet is flat.
     */
    private static float nearFade(double dx, double dy, double dz, double ux, double uz, double vx, double vy, double vz) {
        double uu = ux * ux + uz * uz;
        double vv = vx * vx + vy * vy + vz * vz;
        double uv = ux * vx + uz * vz;
        double du = dx * ux + dz * uz;
        double dv = dx * vx + dy * vy + dz * vz;
        double s = 0.5;
        double t = 0.5;
        for (int i = 0; i < 3; i++) {
            s = Math.max(0.0, Math.min((du - t * uv) / uu, 1.0));
            t = Math.max(0.0, Math.min((dv - s * uv) / vv, 1.0));
        }

        double ex = dx - s * ux - t * vx;
        double ey = dy - t * vy;
        double ez = dz - s * uz - t * vz;
        double f = Math.max(0.0, Math.min((Math.sqrt(ex * ex + ey * ey + ez * ez) - 0.4) / 1.2, 1.0));
        return (float)(f * f * (3.0 - 2.0 * f));
    }

    protected void renderWeather(float a) {
        float rainLevel = this.mc.level.getRainLevel(a);
        if (rainLevel <= 0.0F) {
            return;
        }

        Mob mob = this.mc.cameraTargetPlayer;
        Level level = this.mc.level;
        int x0 = Mth.floor(mob.x);
        int y0 = Mth.floor(mob.y);
        int z0 = Mth.floor(mob.z);
        Tesselator t = Tesselator.instance;
        RenderSystem.disableCull();
        RenderSystem.normal(0.0F, 0.0F, 0.0F);
        double xo = mob.xOld + (mob.x - mob.xOld) * a;
        double yo = mob.yOld + (mob.y - mob.yOld) * a;
        double zo = mob.zOld + (mob.z - mob.zOld) * a;
        this.snowFall.render(level, this.atmosphere, xo, yo, zo, a, rainLevel, this.mc.options.fancyGraphics);
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(770, 771);
        RenderSystem.alphaThreshold(0.01F);
        this.worldLight.turnOn();
        int yMin = Mth.floor(yo);
        int r = this.mc.options.fancyGraphics ? 10 : 5;
        Biome[] biomeBlock = level.getBiomeSource().getBiomeBlock(x0 - r, z0 - r, r * 2 + 1, r * 2 + 1);
        float windX = this.atmosphere.windX;
        float windZ = this.atmosphere.windZ;
        Wind air = this.atmosphere.air;
        RenderSystem.bindTexture(this.mc.textures.loadTexture("/environment/rain.png"));
        t.begin();
        t.offset(-xo, -yo, -zo);
        int p = 0;

        for (int xx = x0 - r; xx <= x0 + r; xx++) {
            for (int zz = z0 - r; zz <= z0 + r; zz++) {
                Biome biome = biomeBlock[p++];
                if (!biome.canRain()) {
                    continue;
                }

                int yTop = Math.max(level.getTopSolidBlock(xx, zz), 0);
                int yy0 = Math.max(y0 - r, yTop);
                int yy1 = Math.max(y0 + r, yTop);
                if (yy0 == yy1) {
                    continue;
                }

                this.random.setSeed(xx * xx * 3121 + xx * 45238971 + zz * zz * 418711 + zz * 13761);
                double xd = xx + 0.5F - mob.x;
                double zd = zz + 0.5F - mob.z;
                float dd = Mth.sqrt(xd * xd + zd * zd) / r;
                float vo = ((this.tick + xx * xx * 3121 + xx * 45238971 + zz * zz * 418711 + zz * 13761 & 31) + a) / 32.0F * (3.0F + this.random.nextFloat());
                float alpha = ((1.0F - dd * dd) * 0.5F + 0.5F) * rainLevel;
                // Lit by the light where it falls past the camera, or where it lands if that is higher.
                t.tex2(level.getLightColor(xx, Math.max(yTop, yMin), zz, 0));
                // The wind carries the drops downwind as they fall, more in a gust: the top of a streak lies upwind of
                // its foot.
                float slant = 0.45F * air.gustAt(xx + 0.5, zz + 0.5, a);
                double sx = -windX * slant * (yy1 - yy0);
                double sz = -windZ * slant * (yy1 - yy0);
                float v0 = yy0 / 4.0F + vo;
                float v1 = yy1 / 4.0F + vo;
                // A slanting sheet may pass right by the eye, where its few texels, cut by the near plane, would veil the
                // whole view: each fades out as it comes within a block and a half of the eye, as smoothly as it moves.
                t.color(1.0F, 1.0F, 1.0F, alpha * nearFade(xo - xx, yo - yy0, zo - zz - 0.5, 1.0, 0.0, sx, yy1 - yy0, sz));
                t.vertexUV(xx + 0, yy0, zz + 0.5, 0.0F, v0);
                t.vertexUV(xx + 1, yy0, zz + 0.5, 1.0F, v0);
                t.vertexUV(xx + 1 + sx, yy1, zz + 0.5 + sz, 1.0F, v1);
                t.vertexUV(xx + 0 + sx, yy1, zz + 0.5 + sz, 0.0F, v1);
                t.color(1.0F, 1.0F, 1.0F, alpha * nearFade(xo - xx - 0.5, yo - yy0, zo - zz, 0.0, 1.0, sx, yy1 - yy0, sz));
                t.vertexUV(xx + 0.5, yy0, zz + 0, 0.0F, v0);
                t.vertexUV(xx + 0.5, yy0, zz + 1, 1.0F, v0);
                t.vertexUV(xx + 0.5 + sx, yy1, zz + 1 + sz, 1.0F, v1);
                t.vertexUV(xx + 0.5 + sx, yy1, zz + 0 + sz, 0.0F, v1);
            }
        }

        t.end();
        t.offset(0.0, 0.0, 0.0);

        this.worldLight.turnOff();
        RenderSystem.enableCull();
        RenderSystem.disableBlend();
        RenderSystem.alphaThreshold(0.1F);
    }

    public void setupGuiScreen() {
        ScreenSizeCalculator ssc = new ScreenSizeCalculator(this.mc.options, this.mc.width, this.mc.height);
        RenderSystem.clear(256);
        RenderSystem.matrixMode(RenderSystem.PROJECTION);
        RenderSystem.loadIdentity();
        RenderSystem.ortho(0.0, ssc.exactWidth, ssc.exactHeight, 0.0, 1000.0, 3000.0);
        RenderSystem.matrixMode(RenderSystem.MODELVIEW);
        RenderSystem.loadIdentity();
        RenderSystem.translate(0.0F, 0.0F, -2000.0F);
    }

    /**
     * The colour of the fog looking ahead, and of the empty space behind the world it is cleared to: the sky along the
     * horizon the way the camera looks, the murk under water, the Nether's slow glow.
     */
    private void setupClearColor(float a) {
        Mob camera = this.mc.cameraTargetPlayer;
        float[] c = this.fogColor;
        if (camera.isUnderLiquid(Material.water)) {
            this.atmosphere.liquidColor(Material.water, this.worldLight, c);
        } else if (camera.isUnderLiquid(Material.lava)) {
            this.atmosphere.liquidColor(Material.lava, this.worldLight, c);
        } else if (this.mc.level.dimension.foggy) {
            this.atmosphere.netherFogColor(c);
        } else {
            Vec3 look = camera.getViewVector(a);
            this.atmosphere.fogColor((float)look.x, (float)look.y, (float)look.z, this.worldLight, c);
        }

        this.fr = c[0];
        this.fg = c[1];
        this.fb = c[2];
        if (this.mc.options.anaglyph3d) {
            float frr = (this.fr * 30.0F + this.fg * 59.0F + this.fb * 11.0F) / 100.0F;
            float fgg = (this.fr * 30.0F + this.fg * 70.0F) / 100.0F;
            float fbb = (this.fr * 30.0F + this.fb * 70.0F) / 100.0F;
            this.fr = frr;
            this.fg = fgg;
            this.fb = fbb;
        }

        RenderSystem.clearColor(this.fr, this.fg, this.fb, 0.0F);
    }

    /**
     * Tells the shaders where the camera is and how it looks, for the fog and the world's light: the view turned back
     * into the world, the camera's place, the size of the view.
     */
    private void writeCamera(double x, double y, double z) {
        FrameUniforms frame = RenderSystem.frame();
        this.viewInverse.set(RenderSystem.getModelView());
        this.viewInverse.invert();
        frame.setMatrix(FrameUniforms.VIEW_INVERSE, this.viewInverse);
        frame.set(FrameUniforms.CAMERA, (float)x, (float)y, (float)z, this.atmosphere.time);
        float w = this.mc.width;
        float h = this.mc.height;
        frame.set(FrameUniforms.VIEWPORT, w, h, 1.0F / w, 1.0F / h);
        frame.upload();
    }

    /**
     * The fog: it fades the world into the sky behind it, closing in with rain, storms and morning mist; it is a murk
     * of the water's or the lava's colour inside them, and the Nether's glow there. Below zero, the fog for the sky.
     */
    private void setupFog(int i, float a) {
        Mob player = this.mc.cameraTargetPlayer;
        // Things drawn without a normal of their own (particles, the rain) are lit from all round.
        RenderSystem.normal(0.0F, 0.0F, 0.0F);
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        if (player.isUnderLiquid(Material.water)) {
            RenderSystem.setFogExp(0.075F, this.fr, this.fg, this.fb);
        } else if (player.isUnderLiquid(Material.lava)) {
            RenderSystem.setFogExp(2.0F, this.fr, this.fg, this.fb);
        } else {
            // In clear air the fog only hides where the terrain ends: it lies in a band at the far edge of it, and
            // closes in from there with rain, storms and morning mist.
            float closing = this.atmosphere.getFogClosing();
            float end = this.mc.levelRenderer.getTerrainReach() * (1.0F - closing * 0.55F);
            float start = end * 0.78F * (1.0F - closing);
            if (i < 0) {
                start = 0.0F;
                end *= 0.8F;
            }

            if (this.mc.level.dimension.foggy) {
                RenderSystem.setFogFlat(0.0F, end, this.fr, this.fg, this.fb);
            } else {
                RenderSystem.setFogLinear(start, end);
            }
        }
    }
}
