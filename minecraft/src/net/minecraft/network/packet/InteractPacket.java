package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class InteractPacket extends Packet {
    public int source;
    public int target;
    public int action;

    public InteractPacket() {
    }

    public InteractPacket(int action, int sourceId, int targetId) {
        this.source = action;
        this.target = sourceId;
        this.action = targetId;
    }

    public void read(DataInputStream dis) throws IOException {
        this.source = dis.readInt();
        this.target = dis.readInt();
        this.action = dis.readByte();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.source);
        dos.writeInt(this.target);
        dos.writeByte(this.action);
    }

    public void handle(PacketListener listener) {
        listener.handleInteract(this);
    }

    public int getEstimatedSize() {
        return 9;
    }
}
