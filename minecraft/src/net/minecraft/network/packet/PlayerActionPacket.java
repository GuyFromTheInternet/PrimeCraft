package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class PlayerActionPacket extends Packet {
    public int x;
    public int y;
    public int z;
    public int face;
    public int action;

    public PlayerActionPacket() {
    }

    public PlayerActionPacket(int action, int x, int y, int z, int face) {
        this.action = action;
        this.x = x;
        this.y = y;
        this.z = z;
        this.face = face;
    }

    public void read(DataInputStream dis) throws IOException {
        this.action = dis.read();
        this.x = dis.readInt();
        this.y = dis.read();
        this.z = dis.readInt();
        this.face = dis.read();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.write(this.action);
        dos.writeInt(this.x);
        dos.write(this.y);
        dos.writeInt(this.z);
        dos.write(this.face);
    }

    public void handle(PacketListener listener) {
        listener.handlePlayerAction(this);
    }

    public int getEstimatedSize() {
        return 11;
    }
}
