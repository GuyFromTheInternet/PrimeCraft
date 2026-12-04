package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class MovePlayerPacket extends Packet {
    public double x;
    public double y;
    public double z;
    public double yView;
    public float yRot;
    public float xRot;
    public boolean onGround;
    public boolean hasPos;
    public boolean hasRot;

    public MovePlayerPacket() {
    }

    public MovePlayerPacket(boolean onGround) {
        this.onGround = onGround;
    }

    public void handle(PacketListener listener) {
        listener.handleMovePlayer(this);
    }

    public void read(DataInputStream dis) throws IOException {
        this.onGround = dis.read() != 0;
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.write(this.onGround ? 1 : 0);
    }

    public int getEstimatedSize() {
        return 1;
    }

    public static class Pos extends MovePlayerPacket {
        public Pos() {
            this.hasPos = true;
        }

        public Pos(double x, double y, double yView, double z, boolean onGround) {
            this.x = x;
            this.y = y;
            this.yView = yView;
            this.z = z;
            this.onGround = onGround;
            this.hasPos = true;
        }

        public void read(DataInputStream dis) throws IOException {
            this.x = dis.readDouble();
            this.y = dis.readDouble();
            this.yView = dis.readDouble();
            this.z = dis.readDouble();
            super.read(dis);
        }

        public void write(DataOutputStream dos) throws IOException {
            dos.writeDouble(this.x);
            dos.writeDouble(this.y);
            dos.writeDouble(this.yView);
            dos.writeDouble(this.z);
            super.write(dos);
        }

        public int getEstimatedSize() {
            return 33;
        }
    }

    public static class PosRot extends MovePlayerPacket {
        public PosRot() {
            this.hasRot = true;
            this.hasPos = true;
        }

        public PosRot(double x, double y, double yView, double z, float yRot, float xRot, boolean onGround) {
            this.x = x;
            this.y = y;
            this.yView = yView;
            this.z = z;
            this.yRot = yRot;
            this.xRot = xRot;
            this.onGround = onGround;
            this.hasRot = true;
            this.hasPos = true;
        }

        public void read(DataInputStream dis) throws IOException {
            this.x = dis.readDouble();
            this.y = dis.readDouble();
            this.yView = dis.readDouble();
            this.z = dis.readDouble();
            this.yRot = dis.readFloat();
            this.xRot = dis.readFloat();
            super.read(dis);
        }

        public void write(DataOutputStream dos) throws IOException {
            dos.writeDouble(this.x);
            dos.writeDouble(this.y);
            dos.writeDouble(this.yView);
            dos.writeDouble(this.z);
            dos.writeFloat(this.yRot);
            dos.writeFloat(this.xRot);
            super.write(dos);
        }

        public int getEstimatedSize() {
            return 41;
        }
    }

    public static class Rot extends MovePlayerPacket {
        public Rot() {
            this.hasRot = true;
        }

        public Rot(float yRot, float xRot, boolean onGround) {
            this.yRot = yRot;
            this.xRot = xRot;
            this.onGround = onGround;
            this.hasRot = true;
        }

        public void read(DataInputStream dis) throws IOException {
            this.yRot = dis.readFloat();
            this.xRot = dis.readFloat();
            super.read(dis);
        }

        public void write(DataOutputStream dos) throws IOException {
            dos.writeFloat(this.yRot);
            dos.writeFloat(this.xRot);
            super.write(dos);
        }

        public int getEstimatedSize() {
            return 9;
        }
    }
}
