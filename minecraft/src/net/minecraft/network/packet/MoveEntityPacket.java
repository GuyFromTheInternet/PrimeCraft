package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class MoveEntityPacket extends Packet {
    public int id;
    public byte xa;
    public byte ya;
    public byte za;
    public byte yRot;
    public byte xRot;
    public boolean hasRot = false;

    public void read(DataInputStream dis) throws IOException {
        this.id = dis.readInt();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.id);
    }

    public void handle(PacketListener listener) {
        listener.handleMoveEntity(this);
    }

    public int getEstimatedSize() {
        return 4;
    }

    public static class Pos extends MoveEntityPacket {
        public void read(DataInputStream dis) throws IOException {
            super.read(dis);
            this.xa = dis.readByte();
            this.ya = dis.readByte();
            this.za = dis.readByte();
        }

        public void write(DataOutputStream dos) throws IOException {
            super.write(dos);
            dos.writeByte(this.xa);
            dos.writeByte(this.ya);
            dos.writeByte(this.za);
        }

        public int getEstimatedSize() {
            return 7;
        }
    }

    public static class PosRot extends MoveEntityPacket {
        public PosRot() {
            this.hasRot = true;
        }

        public void read(DataInputStream dis) throws IOException {
            super.read(dis);
            this.xa = dis.readByte();
            this.ya = dis.readByte();
            this.za = dis.readByte();
            this.yRot = dis.readByte();
            this.xRot = dis.readByte();
        }

        public void write(DataOutputStream dos) throws IOException {
            super.write(dos);
            dos.writeByte(this.xa);
            dos.writeByte(this.ya);
            dos.writeByte(this.za);
            dos.writeByte(this.yRot);
            dos.writeByte(this.xRot);
        }

        public int getEstimatedSize() {
            return 9;
        }
    }

    public static class Rot extends MoveEntityPacket {
        public Rot() {
            this.hasRot = true;
        }

        public void read(DataInputStream dis) throws IOException {
            super.read(dis);
            this.yRot = dis.readByte();
            this.xRot = dis.readByte();
        }

        public void write(DataOutputStream dos) throws IOException {
            super.write(dos);
            dos.writeByte(this.yRot);
            dos.writeByte(this.xRot);
        }

        public int getEstimatedSize() {
            return 6;
        }
    }
}
